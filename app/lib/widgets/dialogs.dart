import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'buttons.dart';
import 'glass.dart';
import 'rd_icon_view.dart';

/// Shows a modal glass dialog with its own navigation layer. Back closes it
/// with null unless [dismissible] is false.
Future<T?> showRdDialog<T>(
  BuildContext context, {
  required String scopeId,
  required Widget Function(
    BuildContext context,
    void Function([T? result]) close,
  )
  builder,
  bool dismissible = true,
  double maxWidth = 560,
}) {
  final navigator = Navigator.of(context, rootNavigator: true);
  return showGeneralDialog<T>(
    context: navigator.context,
    barrierDismissible: dismissible,
    barrierLabel: context.l10n.hintClose,
    barrierColor: context.rd.scrim,
    transitionDuration: context.motion.medium,
    pageBuilder: (dialogContext, _, _) {
      void close([T? result]) {
        if (Navigator.of(dialogContext).canPop()) {
          Navigator.of(dialogContext).pop(result);
        }
      }

      return NavScope(
        scopeId: scopeId,
        modal: true,
        remember: false,
        onCommand: (command) {
          if (command == NavCommand.back) {
            if (dismissible) close();
            return true;
          }
          return false;
        },
        child: SafeArea(
          child: Center(
            child: Padding(
              padding: const EdgeInsets.all(RdSpace.xl),
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: maxWidth),
                child: Builder(builder: (context) => builder(context, close)),
              ),
            ),
          ),
        ),
      );
    },
    transitionBuilder: (context, animation, _, child) {
      final curved = CurvedAnimation(
        parent: animation,
        curve: Curves.easeOutBack,
        reverseCurve: Curves.easeIn,
      );
      return FadeTransition(
        opacity: animation,
        child: ScaleTransition(
          scale: Tween(begin: 0.94, end: 1.0).animate(curved),
          child: child,
        ),
      );
    },
  );
}

/// The standard dialog body: icon, title, message, extra content and actions.
class RdDialogBody extends StatelessWidget {
  const RdDialogBody({
    super.key,
    required this.title,
    this.icon,
    this.iconColor,
    this.message,
    this.content,
    this.actions = const [],
  });

  final String title;
  final IconData? icon;
  final Color? iconColor;
  final String? message;
  final Widget? content;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    // The padding is inside the scroll view, so a focused action's ring and
    // glow are not clipped at the scroll view's edge.
    return GlassPanel(
      strong: true,
      radius: context.radii.xl,
      child: Material(
        type: MaterialType.transparency,
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(RdSpace.xl),
          // Content that arrives later must not push the focused action
          // out of view on a short screen.
          child: NavKeepFocusVisible(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    if (icon != null) ...[
                      Container(
                        width: 44,
                        height: 44,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: (iconColor ?? context.rd.accentColor)
                              .withValues(alpha: 0.15),
                        ),
                        child: RdIconView(
                          icon,
                          color: iconColor ?? context.rd.accentColor,
                        ),
                      ),
                      const SizedBox(width: RdSpace.md),
                    ],
                    Expanded(
                      child: Text(title, style: context.text.headlineSmall),
                    ),
                  ],
                ),
                if (message != null) ...[
                  const SizedBox(height: RdSpace.md),
                  Text(
                    message!,
                    style: context.text.bodyLarge?.copyWith(color: c.textMuted),
                  ),
                ],
                if (content != null) ...[
                  const SizedBox(height: RdSpace.lg),
                  content!,
                ],
                if (actions.isNotEmpty) ...[
                  const SizedBox(height: RdSpace.xl),
                  Wrap(
                    spacing: RdSpace.md,
                    runSpacing: RdSpace.md,
                    alignment: WrapAlignment.end,
                    children: actions,
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A two-choice question. Resolves to true when confirmed.
Future<bool> confirmDialog(
  BuildContext context, {
  required String scopeId,
  required String title,
  required String message,
  required String confirmLabel,
  IconData icon = RdIcons.help,
  String? cancelLabel,
  bool danger = false,
}) async {
  final result = await showRdDialog<bool>(
    context,
    scopeId: scopeId,
    builder: (context, close) => RdDialogBody(
      title: title,
      icon: icon,
      iconColor: danger ? context.rd.danger : null,
      message: message,
      actions: [
        RdButton(
          id: 'cancel',
          label: cancelLabel ?? context.l10n.commonCancel,
          onPressed: () => close(false),
        ),
        RdButton(
          id: 'confirm',
          label: confirmLabel,
          kind: danger ? RdButtonKind.danger : RdButtonKind.primary,
          autofocus: true,
          onPressed: () => close(true),
        ),
      ],
    ),
  );
  return result ?? false;
}

/// An informational dialog with a single OK.
Future<void> infoDialog(
  BuildContext context, {
  required String scopeId,
  required String title,
  required String message,
  IconData icon = RdIcons.info,
  Color? iconColor,
}) {
  return showRdDialog<void>(
    context,
    scopeId: scopeId,
    builder: (context, close) => RdDialogBody(
      title: title,
      icon: icon,
      iconColor: iconColor,
      message: message,
      actions: [
        RdButton(
          id: 'ok',
          label: context.l10n.commonOk,
          kind: RdButtonKind.primary,
          autofocus: true,
          onPressed: close,
        ),
      ],
    ),
  );
}
