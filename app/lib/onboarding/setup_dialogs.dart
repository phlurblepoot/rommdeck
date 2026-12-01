import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';
import 'emulators_step.dart';
import 'library_step.dart';
import 'pair_step.dart';
import 'server_step.dart';

/// Onboarding's steps reopened from Settings (design 05 §5.5: each step can
/// be revisited): the server (address, then pairing again), the library
/// folder and the emulators. B closes them; closing the pairing cancels it.

class _SetupPanel extends StatelessWidget {
  const _SetupPanel({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    // The padding is inside the scroll view, so a focused button's ring
    // and glow are not clipped at the panel's edge.
    return GlassPanel(
      strong: true,
      radius: context.radii.xl,
      padding: EdgeInsets.zero,
      child: Material(
        type: MaterialType.transparency,
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(RdSpace.xxl),
          child: NavKeepFocusVisible(child: child),
        ),
      ),
    );
  }
}

/// Settings → Library folders → "Choose where new downloads go".
Future<void> showLibrarySetup(BuildContext context) => showRdDialog<void>(
  context,
  scopeId: 'dialog/library-setup',
  maxWidth: 820,
  builder: (context, close) =>
      _SetupPanel(child: LibraryStep(standalone: true, onDone: close)),
);

/// Settings → Emulators → "Emulator setup" (with the RetroArch check).
Future<void> showEmulatorSetup(BuildContext context) => showRdDialog<void>(
  context,
  scopeId: 'dialog/emulator-setup',
  maxWidth: 820,
  builder: (context, close) =>
      _SetupPanel(child: EmulatorsStep(standalone: true, onDone: close)),
);

/// Settings → Server → "Change server…": the address, then pairing.
Future<void> showServerSetup(BuildContext context) => showRdDialog<void>(
  context,
  scopeId: 'dialog/server-setup',
  maxWidth: 820,
  builder: (context, close) => _SetupPanel(child: _ServerFlow(onDone: close)),
);

class _ServerFlow extends ConsumerStatefulWidget {
  const _ServerFlow({required this.onDone});

  final VoidCallback onDone;

  @override
  ConsumerState<_ServerFlow> createState() => _ServerFlowState();
}

class _ServerFlowState extends ConsumerState<_ServerFlow> {
  String? _url;
  ServerCheck? _check;
  bool _token = false;

  @override
  Widget build(BuildContext context) {
    final url = _url;
    return AnimatedSwitcher(
      duration: context.motion.medium,
      child: url == null
          ? ServerStep(
              key: const ValueKey('server'),
              onChecked: (u, check) => setState(() {
                _url = u;
                _check = check;
              }),
            )
          : PairStep(
              key: const ValueKey('pair'),
              serverUrl: url,
              check: _check,
              useToken: _token,
              onUseToken: (t) => setState(() => _token = t),
              onCancel: () => setState(() => _url = null),
              onPaired: () {
                ref.invalidate(settingsProvider);
                widget.onDone();
              },
            ),
    );
  }
}

/// Asks for one line of text in a dialog (the on-screen keyboard opens
/// with a controller). The field's controller lives as long as the dialog,
/// so its closing animation never sees it disposed.
Future<String?> showTextPrompt(
  BuildContext context, {
  required String scopeId,
  required String title,
  required IconData icon,
  required String message,
  required String label,
  required String confirmLabel,
  String initial = '',
  String? hint,
  IconData? fieldIcon,
  TextInputType? keyboardType,
}) => showRdDialog<String>(
  context,
  scopeId: scopeId,
  builder: (context, close) => _TextPrompt(
    title: title,
    icon: icon,
    message: message,
    label: label,
    confirmLabel: confirmLabel,
    initial: initial,
    hint: hint,
    fieldIcon: fieldIcon ?? icon,
    keyboardType: keyboardType,
    close: close,
  ),
);

class _TextPrompt extends StatefulWidget {
  const _TextPrompt({
    required this.title,
    required this.icon,
    required this.message,
    required this.label,
    required this.confirmLabel,
    required this.initial,
    required this.hint,
    required this.fieldIcon,
    required this.keyboardType,
    required this.close,
  });

  final String title;
  final IconData icon;
  final String message;
  final String label;
  final String confirmLabel;
  final String initial;
  final String? hint;
  final IconData fieldIcon;
  final TextInputType? keyboardType;
  final void Function([String?]) close;

  @override
  State<_TextPrompt> createState() => _TextPromptState();
}

class _TextPromptState extends State<_TextPrompt> {
  late final TextEditingController _text = TextEditingController(
    text: widget.initial,
  );

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RdDialogBody(
    title: widget.title,
    icon: widget.icon,
    message: widget.message,
    content: NavTextField(
      id: 'prompt-field',
      controller: _text,
      hint: widget.hint,
      label: widget.label,
      icon: widget.fieldIcon,
      keyboardType: widget.keyboardType,
      autofocus: true,
      onSubmitted: (v) => widget.close(v),
    ),
    actions: [
      RdButton(
        id: 'cancel',
        label: context.l10n.commonCancel,
        onPressed: widget.close,
      ),
      RdButton(
        id: 'prompt-ok',
        label: widget.confirmLabel,
        kind: RdButtonKind.primary,
        onPressed: () => widget.close(_text.text),
      ),
    ],
  );
}

/// Settings → Server → "Rename this device": the name RomM shows for it
/// (design 02 §2.3). Sent to RomM when it answers; kept here either way.
Future<void> showRenameDevice(
  BuildContext context,
  WidgetRef ref, {
  required String current,
}) async {
  final container = ProviderScope.containerOf(context, listen: false);
  final l = context.l10n;
  final name = await showTextPrompt(
    context,
    scopeId: 'dialog/rename-device',
    title: l.renameTitle,
    icon: RdIcons.devices,
    message: l.renameMessage,
    label: l.renameLabel,
    hint: l.renameHint,
    confirmLabel: l.renameConfirm,
    initial: current,
  );
  if (name == null || name.trim().isEmpty || name.trim() == current) return;
  final toast = container.read(toastProvider.notifier);
  try {
    final r = await container.read(bridgeProvider).renameDevice(name.trim());
    container.invalidate(settingsProvider);
    if (r.onServer) {
      toast.showText(NoticeLevel.success, (l) => l.renameDone(r.name));
    } else {
      toast.showText(
        NoticeLevel.warning,
        (l) => r.error == null
            ? l.renameHereOnly
            : l.renameHereOnlyDetail(r.error!),
      );
    }
  } catch (e) {
    toast.showText(
      NoticeLevel.error,
      (l) => l.errorCouldNotRename(describeError(e)),
    );
  }
}
