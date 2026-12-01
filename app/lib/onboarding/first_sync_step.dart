import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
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
          ready ? 'Your library is ready' : 'Getting your library',
          ready
              ? 'Everything on your RomM server is on this device\'s list. '
                    'Games download when you play them.'
              : 'RommDeck is reading your RomM library. It keeps going in '
                    'the background if you open Home now.',
          icon: ready ? RdIcons.checkCircle : RdIcons.sync,
        ),
        const SizedBox(height: RdSpace.xl),
        StepCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                ready
                    ? 'Library synced'
                    : p == null
                    ? 'Starting…'
                    : p.label.isEmpty
                    ? 'Syncing'
                    : 'Syncing ${p.label}',
                key: const ValueKey('first-sync-label'),
                style: context.text.titleMedium,
              ),
              const SizedBox(height: RdSpace.md),
              ProgressBar(value: ready ? 1 : (fraction ?? 0.02)),
              if (p != null && !ready) ...[
                const SizedBox(height: RdSpace.sm),
                Text(
                  p.total == 0
                      ? '${p.done} games'
                      : '${p.done} of ${p.total} games',
                  style: context.text.bodyMedium?.copyWith(color: c.textMuted),
                ),
              ],
              if (s != null && !s.online)
                const StepMessage(
                  'RomM is not answering. RommDeck keeps trying; Home works '
                  'with what has arrived.',
                  tone: StepTone.warning,
                ),
            ],
          ),
        ),
        StepButtons(
          children: [
            RdButton(
              id: 'open-home',
              label: 'Open Home',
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
