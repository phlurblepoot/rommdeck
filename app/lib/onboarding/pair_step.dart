import 'dart:async';
import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_text_field.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'step_parts.dart';

/// Step 3: pair with RomM (design 02 §2.3). A QR code of the approval page
/// plus the code in large type; RommDeck polls at the server's interval
/// until approved, denied or expired. **Cancel** (or B) stops polling in
/// the core at once (`pair_cancel`) and goes back to the address. A token
/// pasted from RomM's web UI is the fallback.
class PairStep extends ConsumerStatefulWidget {
  const PairStep({
    super.key,
    required this.serverUrl,
    required this.onPaired,
    required this.onCancel,
    this.check,
    this.useToken = false,
    required this.onUseToken,
  });

  final String serverUrl;
  final ServerCheck? check;
  final bool useToken;
  final ValueChanged<bool> onUseToken;
  final VoidCallback onPaired;
  final VoidCallback onCancel;

  @override
  ConsumerState<PairStep> createState() => _PairStepState();
}

class _PairStepState extends ConsumerState<PairStep> {
  final TextEditingController _token = TextEditingController();
  PairingCode? _code;
  PairState? _pairState;
  DateTime? _expiresAt;
  Timer? _poll;
  Timer? _countdown;
  bool _busy = false;
  String? _error;

  /// Bumped by every new code and by cancelling: answers to an older one
  /// are ignored.
  int _generation = 0;
  bool _approved = false;

  /// Read once: the step cancels its pairing while being disposed, when
  /// `ref` can no longer be used.
  late final RommBridge _bridge;

  @override
  void initState() {
    super.initState();
    _bridge = ref.read(bridgeProvider);
    if (!widget.useToken) unawaited(_start());
  }

  @override
  void didUpdateWidget(PairStep old) {
    super.didUpdateWidget(old);
    if (old.useToken != widget.useToken) {
      if (widget.useToken) {
        unawaited(_stop());
      } else {
        unawaited(_start());
      }
    }
  }

  @override
  void dispose() {
    // Leaving the step any way but approval stops the pairing in the core.
    if (!_approved && _code != null) unawaited(_stop());
    _poll?.cancel();
    _countdown?.cancel();
    _token.dispose();
    super.dispose();
  }

  /// Stops polling here and in the core.
  Future<void> _stop() async {
    _generation++;
    _poll?.cancel();
    _countdown?.cancel();
    try {
      await _bridge.pairCancel();
    } catch (_) {
      // Nothing was running.
    }
  }

  Future<void> _cancel() async {
    await _stop();
    widget.onCancel();
  }

  Future<void> _start() async {
    final generation = ++_generation;
    _poll?.cancel();
    _countdown?.cancel();
    setState(() {
      _code = null;
      _pairState = null;
      _error = null;
    });
    try {
      final code = await _bridge.pairStart(widget.serverUrl);
      if (!mounted || generation != _generation) return;
      setState(() {
        _code = code;
        _pairState = const PairState.pending();
        _expiresAt = DateTime.now().add(Duration(seconds: code.expiresInSecs));
      });
      _countdown = Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
      _schedule(generation);
    } catch (e) {
      if (mounted && generation == _generation) {
        setState(
          () => _pairState = PairState.failed(message: describeError(e)),
        );
      }
    }
  }

  void _schedule(int generation) {
    final code = _code;
    if (code == null) return;
    _poll = Timer(
      Duration(seconds: math.max(1, code.intervalSecs)),
      () => _pollOnce(generation),
    );
  }

  Future<void> _pollOnce(int generation) async {
    if (!mounted || generation != _generation) return;
    PairState state;
    try {
      state = await _bridge.pairPoll();
    } catch (e) {
      state = PairState.failed(message: describeError(e));
    }
    // Cancelled or a new code meanwhile: this answer is not wanted.
    if (!mounted || generation != _generation) return;
    if (state is PairState_Pending &&
        _expiresAt != null &&
        DateTime.now().isAfter(_expiresAt!)) {
      state = const PairState.expired();
    }
    if (state is PairState_Cancelled) return;
    setState(() => _pairState = state);
    switch (state) {
      case PairState_Pending():
        _schedule(generation);
      case PairState_Approved(:final username):
        _approved = true;
        _countdown?.cancel();
        ref
            .read(toastProvider.notifier)
            .showText(NoticeLevel.success, (l) => l.pairConnectedAs(username));
        await ref.read(statusProvider.notifier).refresh();
        widget.onPaired();
      default:
        _countdown?.cancel();
    }
  }

  Future<void> _connectWithToken() async {
    final token = _token.text.trim();
    if (token.isEmpty) {
      setState(() => _error = context.l10n.pairPasteToken);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final status = await _bridge.pairWithToken(widget.serverUrl, token);
      if (!mounted) return;
      setState(() => _busy = false);
      if (status.paired) {
        _approved = true;
        ref
            .read(toastProvider.notifier)
            .showText(NoticeLevel.success, (l) => l.pairConnected);
        ref.read(statusProvider.notifier).set(status);
        widget.onPaired();
      } else {
        setState(() => _error = context.l10n.pairTokenRefused);
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error = context.l10n.pairTokenRefusedDetail(describeError(e));
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) =>
      widget.useToken ? _tokenView(context) : _qrView(context);

  Widget _qrView(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final code = _code;
    final state = _pairState;
    final remaining = _expiresAt?.difference(DateTime.now());
    final (
      String statusText,
      IconData statusIcon,
      Color statusColor,
      bool problem,
    ) = switch (state) {
      null => (l.pairAskingCode, RdIcons.hourglass, c.textMuted, false),
      PairState_Pending() => (
        remaining == null || remaining.isNegative
            ? l.pairWaiting
            : l.pairWaitingExpires(
                '${remaining.inMinutes}:'
                '${(remaining.inSeconds % 60).toString().padLeft(2, '0')}',
              ),
        RdIcons.hourglass,
        c.textMuted,
        false,
      ),
      PairState_Approved(:final username) => (
        l.pairApproved(username),
        RdIcons.checkCircle,
        c.success,
        false,
      ),
      PairState_Denied() => (l.pairDenied, RdIcons.ban, c.danger, true),
      PairState_Expired() => (l.pairExpired, RdIcons.timerOff, c.warning, true),
      PairState_Failed(:final message) => (
        l.pairFailed(message),
        RdIcons.error,
        c.danger,
        true,
      ),
      PairState_Cancelled() => (
        l.pairCancelled,
        RdIcons.close,
        c.textMuted,
        true,
      ),
    };
    // A QR code stays dark on white in every theme: scanners need it.
    final qr = Container(
      width: 232,
      height: 232,
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(
        color: Colors.white,
        borderRadius: BorderRadius.circular(context.radii.lg),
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
                semanticsLabel: l.pairQrCode,
              ),
            ),
    );
    final details = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          l.pairScanOrOpen,
          style: context.text.bodyLarge?.copyWith(color: c.textMuted),
        ),
        SelectableText(
          code?.verificationUrl ?? widget.serverUrl,
          style: context.text.titleSmall,
        ),
        const SizedBox(height: RdSpace.lg),
        Text(
          l.pairEnterCode,
          style: context.text.bodyLarge?.copyWith(color: c.textMuted),
        ),
        const SizedBox(height: RdSpace.xs),
        Text(
          code?.userCode ?? '····-····',
          style: context.text.displayMedium?.copyWith(
            letterSpacing: 4,
            color: problem ? c.textFaint : c.text,
            fontFeatures: const [FontFeature.tabularFigures()],
          ),
        ),
        const SizedBox(height: RdSpace.md),
        Row(
          children: [
            RdIconView(statusIcon, size: 20, color: statusColor),
            const SizedBox(width: RdSpace.sm),
            Expanded(
              // Screen readers hear the pairing's state as it changes; the
              // countdown is left out so it is not read every second.
              child: Semantics(
                liveRegion: true,
                label: state is PairState_Pending ? l.pairWaiting : statusText,
                excludeSemantics: true,
                child: Text(
                  statusText,
                  style: context.text.bodyMedium?.copyWith(color: statusColor),
                ),
              ),
            ),
          ],
        ),
      ],
    );
    final check = widget.check;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(
          l.pairTitle,
          check == null ? l.pairIntro : l.pairIntroVersion(check.version),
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
        StepButtons(
          children: [
            RdButton(
              id: 'cancel-pairing',
              label: l.commonCancel,
              icon: RdIcons.close,
              kind: RdButtonKind.ghost,
              onPressed: _cancel,
            ),
            RdButton(
              id: 'token',
              label: l.pairUseToken,
              icon: RdIcons.key,
              kind: RdButtonKind.ghost,
              onPressed: () => widget.onUseToken(true),
            ),
            RdButton(
              id: 'new-code',
              label: problem ? l.pairGetNewCode : l.pairNewCode,
              icon: RdIcons.refresh,
              kind: problem ? RdButtonKind.primary : RdButtonKind.secondary,
              autofocus: true,
              onPressed: _start,
            ),
          ],
        ),
      ],
    );
  }

  Widget _tokenView(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(l.pairTokenTitle, l.pairTokenIntro, icon: RdIcons.key),
        const SizedBox(height: RdSpace.xl),
        NavTextField(
          id: 'token-field',
          controller: _token,
          hint: l.pairTokenHint,
          label: l.pairTokenLabel,
          icon: RdIcons.key,
          obscure: true,
          autofocus: true,
          onSubmitted: (_) => _connectWithToken(),
        ),
        StepMessage(_error),
        StepButtons(
          busy: _busy,
          children: [
            RdButton(
              id: 'qr',
              label: l.pairWithCode,
              kind: RdButtonKind.ghost,
              onPressed: () => widget.onUseToken(false),
            ),
            RdButton(
              id: 'connect',
              label: l.pairConnect,
              icon: RdIcons.link,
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
