import 'package:material_ui/material_ui.dart';

import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import 'buttons.dart';
import 'glass.dart';
import 'rd_icon_view.dart';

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
          color: context.rd.accentColor.withValues(alpha: 0.8),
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
            RdIconView(RdIcons.error, size: 40, color: context.rd.danger),
            const SizedBox(height: RdSpace.md),
            Text(
              context.l10n.errorSomethingWentWrong,
              style: context.text.titleLarge,
            ),
            const SizedBox(height: RdSpace.xs),
            Text(
              describeError(error),
              style: context.text.bodyMedium?.copyWith(
                color: context.rd.textMuted,
              ),
            ),
            const SizedBox(height: RdSpace.lg),
            RdButton(
              id: 'retry',
              label: context.l10n.commonTryAgain,
              kind: RdButtonKind.primary,
              onPressed: onRetry,
            ),
          ],
        ),
      ),
    );
  }
}
