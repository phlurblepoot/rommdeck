import 'package:material_ui/material_ui.dart';

import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';

enum RdButtonKind { primary, secondary, ghost, danger }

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
  });

  final String id;
  final String label;

  /// What the status bar shows while focused; defaults to [label].
  final String? navLabel;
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
      RdButtonKind.primary => (null, RdAccent.gradient, Colors.white),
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
          Icon(icon, color: fg, size: large ? 26 : 20),
          const SizedBox(width: RdSpace.sm),
        ],
        Flexible(
          child: Text(
            label,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
              color: fg,
              fontWeight: FontWeight.w700,
              fontSize: large ? 18 : 15,
            ),
          ),
        ),
        if (trailing != null) ...[const SizedBox(width: RdSpace.sm), trailing!],
      ],
    );
    return NavFocusable(
      id: id,
      group: group,
      label: navLabel ?? label,
      confirmLabel: label,
      onConfirm: onPressed,
      autofocus: autofocus,
      focusScale: 1.06,
      radius: height / 2,
      child: Opacity(
        opacity: enabled ? 1 : 0.5,
        child: Container(
          height: height,
          padding: EdgeInsets.symmetric(
            horizontal: large ? RdSpace.xl : RdSpace.lg + 2,
          ),
          decoration: BoxDecoration(
            color: fill,
            gradient: gradient,
            borderRadius: BorderRadius.circular(height / 2),
            boxShadow: kind == RdButtonKind.primary
                ? [
                    BoxShadow(
                      color: RdAccent.blue.withValues(alpha: 0.35),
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
    final color = active ? (activeColor ?? RdAccent.primary) : c.text;
    return NavFocusable(
      id: id,
      group: group,
      label: label,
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
        child: Icon(icon, color: color, size: size * 0.5),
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
    final fg = selected ? Colors.white : c.text;
    return NavFocusable(
      id: id,
      group: group,
      label: label,
      confirmLabel: selected ? 'Turn off' : 'Turn on',
      onConfirm: () => onChanged(!selected),
      focusScale: 1.06,
      radius: 20,
      child: AnimatedContainer(
        duration: RdMotion.fast,
        height: 40,
        padding: const EdgeInsets.symmetric(horizontal: RdSpace.lg),
        decoration: BoxDecoration(
          color: selected ? null : c.chip,
          gradient: selected ? RdAccent.gradient : null,
          borderRadius: BorderRadius.circular(20),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              selected
                  ? Icons.check_rounded
                  : (icon ?? Icons.filter_alt_outlined),
              size: 18,
              color: fg,
            ),
            const SizedBox(width: RdSpace.xs + 2),
            Text(
              label,
              style: TextStyle(
                color: fg,
                fontWeight: FontWeight.w700,
                fontSize: 14,
              ),
            ),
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
        borderRadius: BorderRadius.circular(22),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final (value, label, icon) in options)
            NavFocusable(
              id: '$idPrefix:$label',
              group: group,
              label: label,
              confirmLabel: 'Choose',
              onConfirm: () => onChanged(value),
              focusScale: 1.08,
              radius: 19,
              child: AnimatedContainer(
                duration: RdMotion.fast,
                height: 38,
                padding: const EdgeInsets.symmetric(horizontal: RdSpace.md),
                decoration: BoxDecoration(
                  gradient: value == selected ? RdAccent.gradient : null,
                  borderRadius: BorderRadius.circular(19),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(
                      icon,
                      size: 18,
                      color: value == selected ? Colors.white : c.textMuted,
                    ),
                    const SizedBox(width: RdSpace.xs + 2),
                    Text(
                      label,
                      style: TextStyle(
                        color: value == selected ? Colors.white : c.textMuted,
                        fontWeight: FontWeight.w700,
                        fontSize: 14,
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
