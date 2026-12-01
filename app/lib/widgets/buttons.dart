import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'rd_icon_view.dart';

enum RdButtonKind { primary, secondary, ghost, danger }

/// The corner of a pill [height] tall: the theme's pill radius (12 for
/// Frost, fully round for most looks), at most half the height.
double pillRadius(BuildContext context, double height) =>
    context.radii.pill < height / 2 ? context.radii.pill : height / 2;

/// A focusable pill button.
class RdButton extends StatelessWidget {
  const RdButton({
    super.key,
    required this.id,
    required this.label,
    this.icon,
    this.onPressed,
    this.kind = RdButtonKind.secondary,
    this.group,
    this.autofocus = false,
    this.large = false,
    this.expand = false,
    this.trailing,
    this.navLabel,
    this.semanticLabel,
  });

  final String id;
  final String label;

  /// What the status bar shows while focused; defaults to [label].
  final String? navLabel;

  /// What screen readers say; defaults to [label].
  final String? semanticLabel;
  final IconData? icon;
  final VoidCallback? onPressed;
  final RdButtonKind kind;
  final String? group;
  final bool autofocus;
  final bool large;
  final bool expand;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final enabled = onPressed != null;
    final (Color? fill, Gradient? gradient, Color fg) = switch (kind) {
      RdButtonKind.primary => (null, context.rd.accent, c.onAccent),
      RdButtonKind.secondary => (c.chip, null, c.text),
      RdButtonKind.ghost => (Colors.transparent, null, c.text),
      RdButtonKind.danger => (c.danger.withValues(alpha: 0.14), null, c.danger),
    };
    final height = large ? 56.0 : 44.0;
    final content = Row(
      mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        if (icon != null) ...[
          RdIconView(icon, color: fg, size: large ? 26 : 20),
          const SizedBox(width: RdSpace.sm),
        ],
        Flexible(
          child: Text(
            label,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: (large ? context.text.titleMedium : context.text.labelLarge)
                ?.copyWith(color: fg),
          ),
        ),
        if (trailing != null) ...[const SizedBox(width: RdSpace.sm), trailing!],
      ],
    );
    return NavFocusable(
      id: id,
      group: group,
      label: navLabel ?? label,
      semanticLabel: semanticLabel ?? label,
      enabled: enabled,
      confirmLabel: label,
      onConfirm: onPressed,
      autofocus: autofocus,
      focusScale: 1.06,
      radius: pillRadius(context, height),
      child: Opacity(
        opacity: enabled ? 1 : 0.5,
        child: Container(
          // Grows with the text scale (05 §5.10).
          constraints: BoxConstraints(minHeight: height),
          padding: EdgeInsets.symmetric(
            horizontal: large ? RdSpace.xl : RdSpace.lg + 2,
          ),
          decoration: BoxDecoration(
            color: fill,
            gradient: gradient,
            borderRadius: BorderRadius.circular(pillRadius(context, height)),
            boxShadow: kind == RdButtonKind.primary
                ? [
                    BoxShadow(
                      color: context.rd.focusGlow,
                      blurRadius: 16,
                      offset: const Offset(0, 6),
                    ),
                  ]
                : null,
          ),
          child: content,
        ),
      ),
    );
  }
}

/// A round focusable icon button with a label for the status pill and hints.
class RdIconButton extends StatelessWidget {
  const RdIconButton({
    super.key,
    required this.id,
    required this.icon,
    required this.label,
    this.onPressed,
    this.group,
    this.active = false,
    this.activeColor,
    this.size = 44,
  });

  final String id;
  final IconData icon;
  final String label;
  final VoidCallback? onPressed;
  final String? group;
  final bool active;
  final Color? activeColor;
  final double size;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final color = active ? (activeColor ?? context.rd.accentColor) : c.text;
    return NavFocusable(
      id: id,
      group: group,
      label: label,
      enabled: onPressed != null,
      confirmLabel: label,
      onConfirm: onPressed,
      focusScale: 1.1,
      radius: size / 2,
      child: Container(
        width: size,
        height: size,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: active ? color.withValues(alpha: 0.16) : c.chip,
        ),
        child: RdIconView(icon, color: color, size: size * 0.5),
      ),
    );
  }
}

/// A focusable filter chip that toggles.
class RdToggleChip extends StatelessWidget {
  const RdToggleChip({
    super.key,
    required this.id,
    required this.label,
    required this.selected,
    required this.onChanged,
    this.icon,
    this.group,
  });

  final String id;
  final String label;
  final bool selected;
  final ValueChanged<bool> onChanged;
  final IconData? icon;
  final String? group;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final fg = selected ? c.onAccent : c.text;
    return NavFocusable(
      id: id,
      group: group,
      label: label,
      toggled: selected,
      confirmLabel: selected
          ? context.l10n.hintTurnOff
          : context.l10n.hintTurnOn,
      onConfirm: () => onChanged(!selected),
      confirmSound: UiSound.toggle,
      focusScale: 1.06,
      radius: pillRadius(context, 40),
      child: AnimatedContainer(
        duration: context.motion.fast,
        constraints: const BoxConstraints(minHeight: 40),
        padding: const EdgeInsets.symmetric(horizontal: RdSpace.lg),
        decoration: BoxDecoration(
          color: selected ? null : c.chip,
          gradient: selected ? context.rd.accent : null,
          borderRadius: BorderRadius.circular(pillRadius(context, 40)),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            RdIconView(
              selected ? RdIcons.check : (icon ?? RdIcons.filter),
              size: 18,
              color: fg,
            ),
            const SizedBox(width: RdSpace.xs + 2),
            Text(label, style: context.text.labelLarge?.copyWith(color: fg)),
          ],
        ),
      ),
    );
  }
}

/// A row of options where one is chosen (e.g. grid / list, sort order).
class RdSegmented<T> extends StatelessWidget {
  const RdSegmented({
    super.key,
    required this.idPrefix,
    required this.options,
    required this.selected,
    required this.onChanged,
    this.group,
  });

  final String idPrefix;
  final List<(T value, String label, IconData icon)> options;
  final T selected;
  final ValueChanged<T> onChanged;
  final String? group;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Container(
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: c.chip,
        borderRadius: BorderRadius.circular(pillRadius(context, 44)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final (value, label, icon) in options)
            NavFocusable(
              id: '$idPrefix:$value',
              group: group,
              label: label,
              selected: value == selected,
              confirmLabel: context.l10n.hintChoose,
              onConfirm: () => onChanged(value),
              confirmSound: UiSound.toggle,
              focusScale: 1.08,
              radius: pillRadius(context, 38),
              child: AnimatedContainer(
                duration: context.motion.fast,
                constraints: const BoxConstraints(minHeight: 38),
                padding: const EdgeInsets.symmetric(horizontal: RdSpace.md),
                decoration: BoxDecoration(
                  gradient: value == selected ? context.rd.accent : null,
                  borderRadius: BorderRadius.circular(pillRadius(context, 38)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    RdIconView(
                      icon,
                      size: 18,
                      color: value == selected ? c.onAccent : c.textMuted,
                    ),
                    const SizedBox(width: RdSpace.xs + 2),
                    Text(
                      label,
                      style: context.text.labelLarge?.copyWith(
                        color: value == selected ? c.onAccent : c.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }
}
