import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';
import 'rd_icon_view.dart';

/// A section title with an optional trailing note.
class SectionHeader extends StatelessWidget {
  const SectionHeader(this.title, {super.key, this.trailing, this.padding});

  final String title;
  final String? trailing;
  final EdgeInsetsGeometry? padding;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: padding ?? const EdgeInsets.only(bottom: RdSpace.md),
      // A heading for screen readers; it wraps rather than overflows.
      child: Semantics(
        header: true,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.baseline,
          textBaseline: TextBaseline.alphabetic,
          children: [
            Flexible(child: Text(title, style: context.text.titleLarge)),
            if (trailing != null) ...[
              const SizedBox(width: RdSpace.sm),
              Flexible(
                child: Text(
                  trailing!,
                  style: context.text.titleSmall?.copyWith(
                    color: context.rd.textMuted,
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

/// A friendly empty state.
class EmptyState extends StatelessWidget {
  const EmptyState({
    super.key,
    required this.icon,
    required this.title,
    this.message,
    this.action,
  });

  final IconData icon;
  final String title;
  final String? message;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: RdSpace.xl),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 64,
            height: 64,
            decoration: BoxDecoration(shape: BoxShape.circle, color: c.chip),
            child: RdIconView(icon, size: 30, color: c.textMuted),
          ),
          const SizedBox(height: RdSpace.md),
          Text(
            title,
            style: context.text.titleMedium,
            textAlign: TextAlign.center,
          ),
          if (message != null) ...[
            const SizedBox(height: RdSpace.xs),
            Text(
              message!,
              style: context.text.bodyMedium?.copyWith(color: c.textMuted),
              textAlign: TextAlign.center,
            ),
          ],
          if (action != null) ...[const SizedBox(height: RdSpace.lg), action!],
        ],
      ),
    );
  }
}

/// A small label chip (e.g. "Head", "On RomM").
class InfoChip extends StatelessWidget {
  const InfoChip(this.label, {super.key, this.icon, this.color});

  final String label;
  final IconData? icon;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final fg = color ?? c.textMuted;
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: RdSpace.sm + 2,
        vertical: 4,
      ),
      decoration: BoxDecoration(
        color: color == null ? c.chip : color!.withValues(alpha: 0.14),
        borderRadius: BorderRadius.circular(context.radii.pill),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icon != null) ...[
            RdIconView(icon, size: 14, color: fg),
            const SizedBox(width: 4),
          ],
          Flexible(
            child: Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.labelMedium?.copyWith(color: fg),
            ),
          ),
        ],
      ),
    );
  }
}
