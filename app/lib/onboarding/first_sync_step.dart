import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/game_tile.dart' show ProgressBar;
import '../widgets/rd_icon_view.dart';
import 'step_parts.dart';

/// Step 7: the first library sync's progress card, then Home. The sync
/// carries on in the background if Home opens first (Home shows the same
/// progress), so "Open Home" works at any time.
class FirstSyncStep extends ConsumerStatefulWidget {
  const FirstSyncStep({super.key, required this.onDone});

  final VoidCallback onDone;

  @override
  ConsumerState<FirstSyncStep> createState() => _FirstSyncStepState();
}

class _FirstSyncStepState extends ConsumerState<FirstSyncStep> {
  FirstSyncStatus? _status;
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    unawaited(_poll());
    _timer = Timer.periodic(
      const Duration(milliseconds: 500),
      (_) => unawaited(_poll()),
    );
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> _poll() async {
    try {
      final s = await ref.read(bridgeProvider).firstSyncStatus();
      if (!mounted) return;
      setState(() => _status = s);
      if (s.ready) _timer?.cancel();
    } catch (_) {
      // The next tick asks again.
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final s = _status;
    final p = s?.progress;
    final ready = s?.ready ?? false;
    final fraction = p == null || p.total == 0
        ? null
        : (p.done / p.total).clamp(0.0, 1.0);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(
          ready ? l.firstSyncReadyTitle : l.firstSyncTitle,
          ready ? l.firstSyncReadyIntro : l.firstSyncIntro,
          icon: ready ? RdIcons.checkCircle : RdIcons.sync,
        ),
        const SizedBox(height: RdSpace.xl),
        StepCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                ready
                    ? l.firstSyncDone
                    : p == null
                    ? l.firstSyncStarting
                    : p.label.isEmpty
                    ? l.syncStateSyncing
                    : l.firstSyncSyncing(p.label),
                key: const ValueKey('first-sync-label'),
                style: context.text.titleMedium,
              ),
              const SizedBox(height: RdSpace.md),
              ProgressBar(value: ready ? 1 : (fraction ?? 0.02)),
              if (p != null && !ready) ...[
                const SizedBox(height: RdSpace.sm),
                Text(
                  p.total == 0
                      ? l.gamesCount(p.done)
                      : l.firstSyncProgress(p.done, p.total),
                  style: context.text.bodyMedium?.copyWith(color: c.textMuted),
                ),
              ],
              if (s != null && !s.online)
                StepMessage(l.firstSyncOffline, tone: StepTone.warning),
            ],
          ),
        ),
        StepButtons(
          children: [
            RdButton(
              id: 'open-home',
              label: l.firstSyncOpenHome,
              icon: RdIcons.home,
              kind: ready ? RdButtonKind.primary : RdButtonKind.secondary,
              large: true,
              autofocus: true,
              onPressed: widget.onDone,
            ),
          ],
        ),
      ],
    );
  }
}
