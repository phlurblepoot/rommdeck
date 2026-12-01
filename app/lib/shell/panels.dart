import 'package:material_ui/material_ui.dart';

import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';
import 'glyphs.dart';

/// The shell's panels (design 05 §5.1): LT Activity, RT Quick Settings, the
/// Start menu, and the screens they lead to.
enum ShellPanel {
  activity,
  quickSettings,
  mainMenu,
  syncCenter,
  notifications,
  help,
}

/// Where a panel sits.
enum PanelSide { left, right, center }

/// The panel each shell button opens.
ShellPanel? panelForCommand(NavCommand command) => switch (command) {
  NavCommand.panelLeft => ShellPanel.activity,
  NavCommand.panelRight => ShellPanel.quickSettings,
  NavCommand.start => ShellPanel.mainMenu,
  _ => null,
};

/// Shows a glass panel with its own navigation layer: B (or a tap outside)
/// closes it and focus returns to where it was. LT, RT and Start close it
/// too, with the panel they open as the result, so the shell can switch
/// panels in one press ([panelForCommand]).
Future<Object?> showShellPanel(
  BuildContext context, {
  required String scopeId,
  required PanelSide side,
  required String title,
  required IconData icon,
  required Widget Function(
    BuildContext context,
    void Function([Object? result]) close,
  )
  builder,
  double maxWidth = 440,
  Widget? headerTrailing,
}) {
  final navigator = Navigator.of(context, rootNavigator: true);
  return showGeneralDialog<Object>(
    context: navigator.context,
    barrierDismissible: true,
    barrierLabel: context.l10n.panelClose(title),
    barrierColor: context.rd.scrim.withValues(alpha: context.rd.scrim.a * 0.6),
    transitionDuration: context.motion.medium,
    pageBuilder: (dialogContext, _, _) {
      void close([Object? result]) {
        if (Navigator.of(dialogContext).canPop()) {
          Navigator.of(dialogContext).pop(result);
        }
      }

      final body = _PanelBody(
        side: side,
        title: title,
        icon: icon,
        maxWidth: maxWidth,
        onClose: close,
        trailing: headerTrailing,
        child: Builder(builder: (context) => builder(context, close)),
      );
      return NavScope(
        scopeId: scopeId,
        modal: true,
        remember: false,
        onCommand: (command) {
          if (command == NavCommand.back) {
            close();
            return true;
          }
          final next = panelForCommand(command);
          if (next != null) {
            close(next);
            return true;
          }
          return false;
        },
        child: body,
      );
    },
    transitionBuilder: (context, animation, _, child) {
      final reduce = context.reduceMotion;
      final curved = CurvedAnimation(
        parent: animation,
        curve: context.motion.curve,
        reverseCurve: Curves.easeInCubic,
      );
      if (reduce) return FadeTransition(opacity: animation, child: child);
      final Widget moved = switch (side) {
        PanelSide.left || PanelSide.right => SlideTransition(
          position: Tween(
            begin: Offset(side == PanelSide.left ? -0.35 : 0.35, 0),
            end: Offset.zero,
          ).animate(curved),
          child: child,
        ),
        // A slide, not a scale: a focused row's raised copy is laid out at
        // the size it is painted, so scaling would squeeze it.
        PanelSide.center => SlideTransition(
          position: Tween(
            begin: const Offset(0, 0.04),
            end: Offset.zero,
          ).animate(curved),
          child: child,
        ),
      };
      return FadeTransition(opacity: animation, child: moved);
    },
  );
}

class _PanelBody extends StatelessWidget {
  const _PanelBody({
    required this.side,
    required this.title,
    required this.icon,
    required this.maxWidth,
    required this.onClose,
    required this.child,
    this.trailing,
  });

  final PanelSide side;
  final String title;
  final IconData icon;
  final double maxWidth;
  final VoidCallback onClose;
  final Widget? trailing;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final size = MediaQuery.sizeOf(context);
    final gutter = size.width < 900 ? RdSpace.md : RdSpace.lg;
    final width = (size.width - gutter * 2).clamp(0.0, maxWidth);
    final center = side == PanelSide.center;
    final panel = GlassPanel(
      strong: true,
      radius: context.radii.xl,
      child: Material(
        type: MaterialType.transparency,
        child: Column(
          mainAxisSize: center ? MainAxisSize.min : MainAxisSize.max,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(
                RdSpace.xl,
                RdSpace.lg,
                RdSpace.lg,
                RdSpace.sm,
              ),
              child: Row(
                children: [
                  Container(
                    width: 40,
                    height: 40,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: c.accentColor.withValues(alpha: 0.15),
                    ),
                    child: RdIconView(icon, color: c.accentColor, size: 22),
                  ),
                  const SizedBox(width: RdSpace.md),
                  Expanded(
                    child: Text(
                      title,
                      style: context.text.headlineSmall,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  ?trailing,
                  const SizedBox(width: RdSpace.sm),
                  // Touch and mouse close it here; controllers use B.
                  MouseRegion(
                    cursor: SystemMouseCursors.click,
                    child: GestureDetector(
                      onTap: onClose,
                      child: Semantics(
                        container: true,
                        button: true,
                        label: context.l10n.hintClose,
                        excludeSemantics: true,
                        onTap: onClose,
                        child: const Padding(
                          padding: EdgeInsets.all(RdSpace.xs),
                          child: CommandGlyph(NavCommand.back, size: 24),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            Flexible(
              fit: center ? FlexFit.loose : FlexFit.tight,
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(
                  RdSpace.xl,
                  RdSpace.sm,
                  RdSpace.xl,
                  RdSpace.xl,
                ),
                child: child,
              ),
            ),
          ],
        ),
      ),
    );
    return SafeArea(
      child: Padding(
        padding: EdgeInsets.all(gutter),
        child: Align(
          alignment: switch (side) {
            PanelSide.left => Alignment.centerLeft,
            PanelSide.right => Alignment.centerRight,
            PanelSide.center => Alignment.center,
          },
          child: SizedBox(
            width: width,
            height: center ? null : double.infinity,
            child: center
                ? ConstrainedBox(
                    constraints: BoxConstraints(
                      maxHeight: size.height - gutter * 2,
                    ),
                    child: panel,
                  )
                : panel,
          ),
        ),
      ),
    );
  }
}

/// A titled group inside a panel.
class PanelSection extends StatelessWidget {
  const PanelSection({
    super.key,
    required this.title,
    required this.children,
    this.trailing,
    this.first = false,
  });

  final String title;
  final String? trailing;
  final List<Widget> children;

  /// No space above (the first section).
  final bool first;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: EdgeInsets.only(top: first ? 0 : RdSpace.xl),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // A heading for screen readers, with its count.
          Semantics(
            header: true,
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    title.toUpperCase(),
                    semanticsLabel: title,
                    style: context.text.labelMedium?.copyWith(
                      color: context.rd.textMuted,
                      letterSpacing: 1.1,
                    ),
                  ),
                ),
                if (trailing != null)
                  Text(
                    trailing!,
                    style: context.text.labelMedium?.copyWith(
                      color: context.rd.textMuted,
                    ),
                  ),
              ],
            ),
          ),
          const SizedBox(height: RdSpace.sm),
          ...children,
        ],
      ),
    );
  }
}

/// A muted line of text inside a panel.
class PanelNote extends StatelessWidget {
  const PanelNote(this.text, {super.key, this.icon, this.color});

  final String text;
  final IconData? icon;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: RdSpace.xs),
      child: Row(
        children: [
          if (icon != null) ...[
            RdIconView(icon, size: 18, color: color ?? c.textMuted),
            const SizedBox(width: RdSpace.sm),
          ],
          Expanded(
            child: Text(
              text,
              style: context.text.bodyMedium?.copyWith(
                color: color ?? c.textMuted,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// A focusable row in a panel: icon, title, subtitle and an optional
/// trailing widget. Confirm runs [onPressed].
class PanelRow extends StatelessWidget {
  const PanelRow({
    super.key,
    required this.id,
    required this.title,
    this.subtitle,
    this.icon,
    this.iconColor,
    this.trailing,
    this.onPressed,
    this.confirmLabel,
    this.autofocus = false,
    this.group,
  });

  final String id;
  final String title;
  final String? subtitle;
  final IconData? icon;
  final Color? iconColor;
  final Widget? trailing;
  final VoidCallback? onPressed;
  final String? confirmLabel;
  final bool autofocus;
  final String? group;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.sm),
      child: NavFocusable(
        id: id,
        group: group,
        label: title,
        semanticLabel: a11yList(context.l10n, [title, subtitle]),
        confirmLabel: onPressed == null
            ? null
            : (confirmLabel ?? context.l10n.hintOpen),
        onConfirm: onPressed,
        autofocus: autofocus,
        focusScale: 1.02,
        radius: context.radii.lg,
        // The raised copy is drawn in the app's overlay, outside the
        // panel's Material: keep the text style the same in both.
        child: _Ink(
          child: Container(
            padding: const EdgeInsets.symmetric(
              horizontal: RdSpace.md,
              vertical: RdSpace.md,
            ),
            decoration: BoxDecoration(
              color: c.chip.withValues(alpha: c.chip.a * 0.7),
              borderRadius: BorderRadius.circular(context.radii.lg),
            ),
            child: Row(
              children: [
                if (icon != null) ...[
                  RdIconView(icon, size: 22, color: iconColor ?? c.text),
                  const SizedBox(width: RdSpace.md),
                ],
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        title,
                        style: context.text.titleSmall,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      if (subtitle != null)
                        Text(
                          subtitle!,
                          style: context.text.bodySmall?.copyWith(
                            color: c.textMuted,
                          ),
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                        ),
                    ],
                  ),
                ),
                if (trailing != null) ...[
                  const SizedBox(width: RdSpace.sm),
                  trailing!,
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// The panel's text defaults, also for a row's raised (focused) copy, which
/// is drawn in the app's overlay.
class _Ink extends StatelessWidget {
  const _Ink({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) =>
      Material(type: MaterialType.transparency, child: child);
}

/// Wraps a focusable's child so its raised copy draws text like the panel.
Widget panelInk(Widget child) => _Ink(child: child);

/// A full-width button for a panel's actions.
class PanelButton extends StatelessWidget {
  const PanelButton({
    super.key,
    required this.id,
    required this.label,
    this.icon,
    this.onPressed,
    this.primary = false,
    this.autofocus = false,
  });

  final String id;
  final String label;
  final IconData? icon;
  final VoidCallback? onPressed;
  final bool primary;
  final bool autofocus;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: RdSpace.sm),
    child: RdButton(
      id: id,
      label: label,
      icon: icon,
      onPressed: onPressed,
      kind: primary ? RdButtonKind.primary : RdButtonKind.secondary,
      expand: true,
      autofocus: autofocus,
    ),
  );
}
