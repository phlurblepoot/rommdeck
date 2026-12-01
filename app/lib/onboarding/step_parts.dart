import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';
import '../widgets/rd_icon_view.dart';

/// A step's title and what it is for.
class StepTitle extends StatelessWidget {
  const StepTitle(this.title, this.body, {super.key, this.icon});

  final String title;
  final String body;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (icon != null) ...[
          Container(
            width: 56,
            height: 56,
            decoration: BoxDecoration(
              gradient: c.accent,
              borderRadius: BorderRadius.circular(context.radii.lg),
            ),
            child: RdIconView(icon, color: c.onAccent, size: 30),
          ),
          const SizedBox(height: RdSpace.lg),
        ],
        Text(title, style: context.text.headlineMedium),
        const SizedBox(height: RdSpace.sm),
        Text(body, style: context.text.bodyLarge?.copyWith(color: c.textMuted)),
      ],
    );
  }
}

enum StepTone { info, success, warning, error }

/// One line of status: a problem, a warning or a confirmation.
class StepMessage extends StatelessWidget {
  const StepMessage(this.text, {super.key, this.tone = StepTone.error});

  final String? text;
  final StepTone tone;

  @override
  Widget build(BuildContext context) {
    final message = text;
    if (message == null) return const SizedBox.shrink();
    final c = context.rd;
    final (icon, color) = switch (tone) {
      StepTone.info => (RdIcons.info, c.textMuted),
      StepTone.success => (RdIcons.checkCircle, c.success),
      StepTone.warning => (RdIcons.warning, c.warning),
      StepTone.error => (RdIcons.error, c.danger),
    };
    return Padding(
      padding: const EdgeInsets.only(top: RdSpace.md),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          RdIconView(icon, color: color, size: 20),
          const SizedBox(width: RdSpace.sm),
          Expanded(
            child: Text(
              message,
              style: context.text.bodyMedium?.copyWith(color: color),
            ),
          ),
        ],
      ),
    );
  }
}

/// The step's buttons, right-aligned, wrapping on narrow screens.
class StepButtons extends StatelessWidget {
  const StepButtons({super.key, required this.children, this.busy = false});

  final List<Widget> children;
  final bool busy;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: RdSpace.xl),
      // Right-aligned across the whole step, wrapping on narrow screens.
      child: Align(
        alignment: Alignment.centerRight,
        child: Wrap(
          alignment: WrapAlignment.end,
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: RdSpace.md,
          runSpacing: RdSpace.md,
          children: [
            if (busy)
              const SizedBox(
                width: 22,
                height: 22,
                child: CircularProgressIndicator(strokeWidth: 2.5),
              ),
            ...children,
          ],
        ),
      ),
    );
  }
}

/// A rounded card inside a step.
class StepCard extends StatelessWidget {
  const StepCard({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(RdSpace.lg),
      decoration: BoxDecoration(
        color: context.rd.glassFillStrong.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(context.radii.lg),
      ),
      child: child,
    );
  }
}
