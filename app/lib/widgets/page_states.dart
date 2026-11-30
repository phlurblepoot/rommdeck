import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';
import 'buttons.dart';
import 'glass.dart';

/// Placeholder shown while a page's data loads.
class PageLoading extends StatelessWidget {
  const PageLoading({super.key});

  @override
  Widget build(BuildContext context) {
    return Center(
      child: SizedBox(
        width: 40,
        height: 40,
        child: CircularProgressIndicator(
          strokeWidth: 3,
          color: RdAccent.primary.withValues(alpha: 0.8),
        ),
      ),
    );
  }
}

/// A page-level error with a retry.
class PageError extends StatelessWidget {
  const PageError({super.key, required this.error, required this.onRetry});

  final Object error;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: GlassPanel(
        strong: true,
        padding: const EdgeInsets.all(RdSpace.xl),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              Icons.error_outline_rounded,
              size: 40,
              color: context.rd.danger,
            ),
            const SizedBox(height: RdSpace.md),
            Text('Something went wrong', style: context.text.titleLarge),
            const SizedBox(height: RdSpace.xs),
            Text(
              '$error',
              style: context.text.bodyMedium?.copyWith(
                color: context.rd.textMuted,
              ),
            ),
            const SizedBox(height: RdSpace.lg),
            RdButton(
              id: 'retry',
              label: 'Try again',
              kind: RdButtonKind.primary,
              onPressed: onRetry,
            ),
          ],
        ),
      ),
    );
  }
}
