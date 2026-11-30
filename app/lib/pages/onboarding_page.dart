import 'dart:async';
import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../shell/background.dart';
import '../shell/bottom_bar.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/glass.dart';

enum OnboardingStep { welcome, server, storage, pair, token }

/// First run (design 05 §5.5 Onboarding, 02 §2.3 Pairing): welcome, server
/// address, Android storage access, then QR pairing, with a token fallback.
/// The library folder, emulator and display steps come in later milestones.
class OnboardingPage extends ConsumerStatefulWidget {
  const OnboardingPage({super.key});

  @override
  ConsumerState<OnboardingPage> createState() => _OnboardingPageState();
}

class _OnboardingPageState extends ConsumerState<OnboardingPage> {
  OnboardingStep _step = OnboardingStep.welcome;
  late final TextEditingController _url = TextEditingController(
    text:
        ref.read(statusProvider).serverUrl ??
        (kDemoMode ? 'https://romm.example' : ''),
  );
  final TextEditingController _token = TextEditingController();
  bool _busy = false;
  String? _error;
  String _serverUrl = '';
  ServerCheck? _check;
  PairingCode? _code;
  PairState? _pairState;
  DateTime? _expiresAt;
  Timer? _poll;
  Timer? _countdown;
  late final AppLifecycleListener _lifecycle;

  RommBridge get _bridge => ref.read(bridgeProvider);

  @override
  void initState() {
    super.initState();
    // Returning from Android's settings screen re-checks storage access.
    _lifecycle = AppLifecycleListener(onResume: _onResume);
  }

  @override
  void dispose() {
    _poll?.cancel();
    _countdown?.cancel();
    _lifecycle.dispose();
    _url.dispose();
    _token.dispose();
    super.dispose();
  }

  void _go(OnboardingStep step) {
    if (step != OnboardingStep.pair) {
      _poll?.cancel();
      _countdown?.cancel();
    }
    setState(() {
      _step = step;
      _error = null;
    });
    if (step == OnboardingStep.pair) unawaited(_startPairing());
  }

  bool _back() {
    switch (_step) {
      case OnboardingStep.welcome:
        return false;
      case OnboardingStep.server:
        _go(OnboardingStep.welcome);
      case OnboardingStep.storage ||
          OnboardingStep.pair ||
          OnboardingStep.token:
        _go(OnboardingStep.server);
    }
    return true;
  }

  static String normalizeUrl(String raw) {
    var url = raw.trim();
    if (url.isEmpty) return url;
    if (!url.contains('://')) url = 'https://$url';
    while (url.endsWith('/')) {
      url = url.substring(0, url.length - 1);
    }
    return url;
  }

  Future<void> _checkServer() async {
    final url = normalizeUrl(_url.text);
    if (url.isEmpty) {
      setState(() => _error = 'Type the address of your RomM server.');
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final check = await _bridge.pairCheckServer(url);
      if (!mounted) return;
      _check = check;
      _serverUrl = check.url.isEmpty ? url : check.url;
      if (!check.supported) {
        setState(() {
          _busy = false;
          _error =
              check.message ??
              'RomM ${check.version} is too old. RommDeck needs RomM 5.4 or newer.';
        });
        return;
      }
      final access = await ref
          .read(platformServicesProvider)
          .hasAllFilesAccess();
      if (!mounted) return;
      setState(() => _busy = false);
      _go(access == false ? OnboardingStep.storage : OnboardingStep.pair);
    } catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error =
              'Could not reach $url. Check the address and that the server is running.\n$e';
        });
      }
    }
  }

  Future<void> _onResume() async {
    if (_step == OnboardingStep.storage) await _recheckStorage();
  }

  Future<void> _recheckStorage() async {
    final access = await ref.read(platformServicesProvider).hasAllFilesAccess();
    if (!mounted) return;
    if (access != false) {
      _go(OnboardingStep.pair);
    } else {
      setState(
        () => _error = 'RommDeck still has no access to shared storage.',
      );
    }
  }

  Future<void> _startPairing() async {
    _poll?.cancel();
    _countdown?.cancel();
    setState(() {
      _code = null;
      _pairState = null;
      _error = null;
    });
    try {
      final code = await _bridge.pairStart(_serverUrl);
      if (!mounted || _step != OnboardingStep.pair) return;
      setState(() {
        _code = code;
        _pairState = const PairState.pending();
        _expiresAt = DateTime.now().add(Duration(seconds: code.expiresInSecs));
      });
      _countdown = Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
      _schedulePoll();
    } catch (e) {
      if (mounted) setState(() => _pairState = PairState.failed(message: '$e'));
    }
  }

  void _schedulePoll() {
    final code = _code;
    if (code == null) return;
    _poll = Timer(Duration(seconds: math.max(1, code.intervalSecs)), _pollOnce);
  }

  Future<void> _pollOnce() async {
    if (!mounted || _step != OnboardingStep.pair) return;
    PairState state;
    try {
      state = await _bridge.pairPoll();
    } catch (e) {
      state = PairState.failed(message: '$e');
    }
    if (!mounted || _step != OnboardingStep.pair) return;
    if (state is PairState_Pending &&
        _expiresAt != null &&
        DateTime.now().isAfter(_expiresAt!)) {
      state = const PairState.expired();
    }
    setState(() => _pairState = state);
    switch (state) {
      case PairState_Pending():
        _schedulePoll();
      case PairState_Approved(:final username):
        _countdown?.cancel();
        ref
            .read(toastProvider.notifier)
            .show(NoticeLevel.success, 'Connected to RomM as $username');
        await ref.read(statusProvider.notifier).refresh();
      default:
        _countdown?.cancel();
    }
  }

  Future<void> _connectWithToken() async {
    final token = _token.text.trim();
    if (token.isEmpty) {
      setState(() => _error = 'Paste a client API token from RomM.');
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final status = await _bridge.pairWithToken(_serverUrl, token);
      if (!mounted) return;
      setState(() => _busy = false);
      if (status.paired) {
        ref
            .read(toastProvider.notifier)
            .show(NoticeLevel.success, 'Connected to RomM');
        ref.read(statusProvider.notifier).set(status);
      } else {
        setState(() => _error = 'RomM did not accept that token.');
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error = 'RomM did not accept that token: $e';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final content = switch (_step) {
      OnboardingStep.welcome => _welcome(context),
      OnboardingStep.server => _server(context),
      OnboardingStep.storage => _storage(context),
      OnboardingStep.pair => _pair(context),
      OnboardingStep.token => _tokenStep(context),
    };
    return NavCommandListener(
      onCommand: (command) => command == NavCommand.back && _back(),
      child: Material(
        type: MaterialType.transparency,
        child: Stack(
          fit: StackFit.expand,
          children: [
            const ShellBackground(),
            SafeArea(
              child: Column(
                children: [
                  Expanded(
                    child: Center(
                      child: SingleChildScrollView(
                        padding: const EdgeInsets.all(RdSpace.xl),
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 820),
                          child: GlassPanel(
                            padding: const EdgeInsets.all(RdSpace.xxl),
                            child: AnimatedSwitcher(
                              duration: RdMotion.medium,
                              layoutBuilder: (current, previous) => Stack(
                                alignment: Alignment.topCenter,
                                children: [...previous, ?current],
                              ),
                              child: NavScope(
                                key: ValueKey(_step),
                                scopeId: 'onboarding/${_step.name}',
                                child: content,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(
                      RdSpace.xl,
                      0,
                      RdSpace.xl,
                      RdSpace.lg,
                    ),
                    child: ValueListenableBuilder<NavFocusInfo>(
                      valueListenable: NavRoot.of(context).focusInfo,
                      builder: (context, info, _) => Row(
                        children: [
                          ButtonHints(
                            hints: [
                              if (_step != OnboardingStep.welcome)
                                const ButtonHint('B', 'Back', NavCommand.back),
                            ],
                          ),
                          const Spacer(),
                          _StepDots(step: _step),
                          const Spacer(),
                          ButtonHints(
                            hints: [
                              if (info.confirmLabel != null)
                                ButtonHint(
                                  'A',
                                  info.confirmLabel!,
                                  NavCommand.confirm,
                                ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _title(BuildContext context, String title, String body) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(title, style: context.text.headlineMedium),
        const SizedBox(height: RdSpace.sm),
        Text(
          body,
          style: context.text.bodyLarge?.copyWith(color: context.rd.textMuted),
        ),
      ],
    );
  }

  Widget _errorText(BuildContext context) {
    if (_error == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: RdSpace.md),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(Icons.error_outline_rounded, color: context.rd.danger, size: 20),
          const SizedBox(width: RdSpace.sm),
          Expanded(
            child: Text(
              _error!,
              style: context.text.bodyMedium?.copyWith(
                color: context.rd.danger,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _welcome(BuildContext context) {
    final mode = ref.watch(themeModeProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Container(
          width: 64,
          height: 64,
          decoration: BoxDecoration(
            gradient: RdAccent.gradient,
            borderRadius: BorderRadius.circular(20),
          ),
          child: const Icon(
            Icons.sports_esports_rounded,
            color: Colors.white,
            size: 36,
          ),
        ),
        const SizedBox(height: RdSpace.lg),
        _title(
          context,
          'Welcome to RommDeck',
          'Play your RomM library on this device. Your saves, play time and favourites follow you everywhere you play.',
        ),
        const SizedBox(height: RdSpace.xl),
        Text('Look', style: context.text.titleSmall),
        const SizedBox(height: RdSpace.sm),
        RdSegmented<ThemeMode>(
          idPrefix: 'theme',
          options: const [
            (ThemeMode.light, 'Light', Icons.light_mode_rounded),
            (ThemeMode.dark, 'Dark', Icons.dark_mode_rounded),
            (ThemeMode.system, 'System', Icons.brightness_auto_rounded),
          ],
          selected: mode,
          onChanged: ref.read(themeModeProvider.notifier).set,
        ),
        const SizedBox(height: RdSpace.xl),
        Align(
          alignment: Alignment.centerRight,
          child: RdButton(
            id: 'start',
            label: 'Get started',
            icon: Icons.arrow_forward_rounded,
            kind: RdButtonKind.primary,
            large: true,
            autofocus: true,
            onPressed: () => _go(OnboardingStep.server),
          ),
        ),
      ],
    );
  }

  Widget _server(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        _title(
          context,
          'Your RomM server',
          'Type the address you use to open RomM in a browser.',
        ),
        const SizedBox(height: RdSpace.xl),
        NavTextField(
          id: 'url',
          controller: _url,
          hint: 'https://romm.example.com',
          label: 'Server address',
          icon: Icons.dns_rounded,
          keyboardType: TextInputType.url,
          autofocus: true,
          onSubmitted: (_) => _checkServer(),
        ),
        _errorText(context),
        const SizedBox(height: RdSpace.xl),
        Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: [
            if (_busy) ...[
              const SizedBox(
                width: 22,
                height: 22,
                child: CircularProgressIndicator(strokeWidth: 2.5),
              ),
              const SizedBox(width: RdSpace.md),
            ],
            RdButton(
              id: 'continue',
              label: 'Continue',
              icon: Icons.arrow_forward_rounded,
              kind: RdButtonKind.primary,
              large: true,
              onPressed: _busy ? null : _checkServer,
            ),
          ],
        ),
      ],
    );
  }

  Widget _storage(BuildContext context) {
    final platform = ref.read(platformServicesProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        _title(
          context,
          'Allow access to your games folder',
          'RommDeck keeps games and saves in shared storage so your emulators can open them. '
              'Android asks you to allow "All files access" for RommDeck on the next screen.',
        ),
        _errorText(context),
        const SizedBox(height: RdSpace.xl),
        Wrap(
          alignment: WrapAlignment.end,
          spacing: RdSpace.md,
          runSpacing: RdSpace.md,
          children: [
            RdButton(
              id: 'skip',
              label: 'Skip for now',
              kind: RdButtonKind.ghost,
              onPressed: () => _go(OnboardingStep.pair),
            ),
            RdButton(
              id: 'recheck',
              label: 'Check again',
              icon: Icons.refresh_rounded,
              onPressed: _recheckStorage,
            ),
            RdButton(
              id: 'allow',
              label: 'Allow access',
              icon: Icons.folder_open_rounded,
              kind: RdButtonKind.primary,
              large: true,
              autofocus: true,
              onPressed: () async {
                await platform.requestAllFilesAccess();
                await _recheckStorage();
              },
            ),
          ],
        ),
      ],
    );
  }

  Widget _pair(BuildContext context) {
    final c = context.rd;
    final code = _code;
    final state = _pairState;
    final remaining = _expiresAt?.difference(DateTime.now());
    final (
      String statusText,
      IconData statusIcon,
      Color statusColor,
      bool problem,
    ) = switch (state) {
      null => (
        'Asking RomM for a code…',
        Icons.hourglass_top_rounded,
        c.textMuted,
        false,
      ),
      PairState_Pending() => (
        'Waiting for approval${remaining == null || remaining.isNegative ? '' : ' · code expires in ${remaining.inMinutes}:${(remaining.inSeconds % 60).toString().padLeft(2, '0')}'}',
        Icons.hourglass_top_rounded,
        c.textMuted,
        false,
      ),
      PairState_Approved(:final username) => (
        'Approved. Signed in as $username',
        Icons.check_circle_rounded,
        c.success,
        false,
      ),
      PairState_Denied() => (
        'The request was denied in RomM.',
        Icons.block_rounded,
        c.danger,
        true,
      ),
      PairState_Expired() => (
        'This code expired.',
        Icons.timer_off_rounded,
        c.warning,
        true,
      ),
      PairState_Failed(:final message) => (
        'Pairing failed: $message',
        Icons.error_outline_rounded,
        c.danger,
        true,
      ),
    };
    final qr = Container(
      width: 232,
      height: 232,
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(
        color: Colors.white,
        borderRadius: BorderRadius.circular(RdRadius.lg),
      ),
      child: code == null
          ? const Center(child: CircularProgressIndicator(strokeWidth: 3))
          : Opacity(
              opacity: problem ? 0.25 : 1,
              child: QrImageView(
                data: code.verificationUrl,
                padding: EdgeInsets.zero,
                eyeStyle: const QrEyeStyle(
                  eyeShape: QrEyeShape.square,
                  color: Color(0xFF151A2D),
                ),
                dataModuleStyle: const QrDataModuleStyle(
                  dataModuleShape: QrDataModuleShape.square,
                  color: Color(0xFF151A2D),
                ),
                semanticsLabel: 'Pairing QR code',
              ),
            ),
    );
    final details = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          'Scan with your phone, or open',
          style: context.text.bodyLarge?.copyWith(color: c.textMuted),
        ),
        SelectableText(
          code?.verificationUrl ?? _serverUrl,
          style: context.text.titleSmall,
        ),
        const SizedBox(height: RdSpace.lg),
        Text(
          'and enter this code',
          style: context.text.bodyLarge?.copyWith(color: c.textMuted),
        ),
        const SizedBox(height: RdSpace.xs),
        Text(
          code?.userCode ?? '····-····',
          style: TextStyle(
            fontSize: 52,
            fontWeight: FontWeight.w900,
            letterSpacing: 4,
            color: problem ? c.textFaint : c.text,
            fontFeatures: const [FontFeature.tabularFigures()],
          ),
        ),
        const SizedBox(height: RdSpace.md),
        Row(
          children: [
            Icon(statusIcon, size: 20, color: statusColor),
            const SizedBox(width: RdSpace.sm),
            Expanded(
              child: Text(
                statusText,
                style: context.text.bodyMedium?.copyWith(color: statusColor),
              ),
            ),
          ],
        ),
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        _title(
          context,
          'Pair with RomM',
          'Approve RommDeck from a phone or computer that is signed in to RomM'
              '${_check == null ? '' : ' (RomM ${_check!.version})'}.',
        ),
        const SizedBox(height: RdSpace.xl),
        LayoutBuilder(
          builder: (context, constraints) => constraints.maxWidth >= 600
              ? Row(
                  children: [
                    qr,
                    const SizedBox(width: RdSpace.xxl),
                    Expanded(child: details),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    qr,
                    const SizedBox(height: RdSpace.lg),
                    details,
                  ],
                ),
        ),
        const SizedBox(height: RdSpace.xl),
        Wrap(
          alignment: WrapAlignment.end,
          spacing: RdSpace.md,
          runSpacing: RdSpace.md,
          children: [
            RdButton(
              id: 'token',
              label: 'Use a token instead',
              icon: Icons.key_rounded,
              kind: RdButtonKind.ghost,
              onPressed: () => _go(OnboardingStep.token),
            ),
            RdButton(
              id: 'new-code',
              label: problem ? 'Get a new code' : 'New code',
              icon: Icons.refresh_rounded,
              kind: problem ? RdButtonKind.primary : RdButtonKind.secondary,
              autofocus: true,
              onPressed: _startPairing,
            ),
          ],
        ),
      ],
    );
  }

  Widget _tokenStep(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        _title(
          context,
          'Use a token',
          'In RomM, open your profile, create a client API token, and paste it here.',
        ),
        const SizedBox(height: RdSpace.xl),
        NavTextField(
          id: 'token-field',
          controller: _token,
          hint: 'rmm_…',
          label: 'API token',
          icon: Icons.key_rounded,
          obscure: true,
          autofocus: true,
          onSubmitted: (_) => _connectWithToken(),
        ),
        _errorText(context),
        const SizedBox(height: RdSpace.xl),
        Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: [
            RdButton(
              id: 'qr',
              label: 'Pair with a code',
              kind: RdButtonKind.ghost,
              onPressed: () => _go(OnboardingStep.pair),
            ),
            const SizedBox(width: RdSpace.md),
            if (_busy) ...[
              const SizedBox(
                width: 22,
                height: 22,
                child: CircularProgressIndicator(strokeWidth: 2.5),
              ),
              const SizedBox(width: RdSpace.md),
            ],
            RdButton(
              id: 'connect',
              label: 'Connect',
              icon: Icons.link_rounded,
              kind: RdButtonKind.primary,
              large: true,
              onPressed: _busy ? null : _connectWithToken,
            ),
          ],
        ),
      ],
    );
  }
}

class _StepDots extends StatelessWidget {
  const _StepDots({required this.step});

  final OnboardingStep step;

  @override
  Widget build(BuildContext context) {
    final index = switch (step) {
      OnboardingStep.welcome => 0,
      OnboardingStep.server => 1,
      OnboardingStep.storage => 2,
      OnboardingStep.pair || OnboardingStep.token => 3,
    };
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < 4; i++)
          AnimatedContainer(
            duration: RdMotion.medium,
            curve: Curves.easeOutBack,
            margin: const EdgeInsets.symmetric(horizontal: 3),
            width: i == index ? 24 : 8,
            height: 8,
            decoration: BoxDecoration(
              gradient: i == index ? RdAccent.gradient : null,
              color: i == index
                  ? null
                  : context.rd.textFaint.withValues(alpha: 0.5),
              borderRadius: BorderRadius.circular(4),
            ),
          ),
      ],
    );
  }
}
