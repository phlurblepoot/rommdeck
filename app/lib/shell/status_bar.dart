import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../home/home_controller.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/game_tile.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';

/// The status bar (design 05 §5.1): avatar, sync and download indicators on
/// the left; the focused item's name in a centre pill; clock, battery and
/// network on the right.
class StatusBar extends ConsumerWidget {
  const StatusBar({super.key, this.fallbackTitle});

  final String? fallbackTitle;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final width = MediaQuery.sizeOf(context).width;
    final compact = width < 900;
    return SizedBox(
      height: 60,
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.xl,
          vertical: RdSpace.sm,
        ),
        child: Stack(
          alignment: Alignment.center,
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const _Avatar(),
                  const SizedBox(width: RdSpace.sm),
                  const _SyncIndicator(),
                  const SizedBox(width: RdSpace.sm),
                  const _DownloadIndicator(),
                ],
              ),
            ),
            ConstrainedBox(
              constraints: BoxConstraints(
                maxWidth: compact ? width * 0.42 : 520,
              ),
              child: _TitlePill(fallback: fallbackTitle),
            ),
            Align(
              alignment: Alignment.centerRight,
              child: GlassPill(
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const _NetworkIcon(),
                    const SizedBox(width: RdSpace.sm),
                    RdIconView(
                      RdIcons.battery,
                      size: 18,
                      color: context.rd.textMuted,
                    ),
                    const SizedBox(width: RdSpace.sm),
                    const _Clock(),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Avatar extends ConsumerWidget {
  const _Avatar();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final name = ref.watch(statusProvider.select((s) => s.username)) ?? '?';
    return Container(
      width: 40,
      height: 40,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: context.rd.accent,
        border: Border.all(color: context.rd.glassRim, width: 2),
      ),
      alignment: Alignment.center,
      child: Text(
        name.isEmpty ? '?' : name.characters.first.toUpperCase(),
        style: context.text.titleMedium?.copyWith(color: context.rd.onAccent),
      ),
    );
  }
}

enum _SyncState { synced, syncing, offline, conflict }

class _SyncIndicator extends ConsumerWidget {
  const _SyncIndicator();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final online = ref.watch(statusProvider.select((s) => s.online));
    final conflicts = ref.watch(pendingConflictsProvider).value ?? const [];
    final syncing = ref.watch(
      homeControllerProvider.select((s) => s.layout?.syncProgress != null),
    );
    final state = !online
        ? _SyncState.offline
        : conflicts.isNotEmpty
        ? _SyncState.conflict
        : syncing
        ? _SyncState.syncing
        : _SyncState.synced;
    final (icon, color, label) = switch (state) {
      _SyncState.synced => (RdIcons.synced, c.success, 'Synced'),
      _SyncState.syncing => (RdIcons.sync, context.rd.accentColor, 'Syncing'),
      _SyncState.offline => (RdIcons.cloudOff, c.textMuted, 'Offline'),
      _SyncState.conflict => (RdIcons.syncProblem, c.danger, 'Conflict'),
    };
    return Semantics(
      label: 'Sync: $label',
      child: GlassPill(
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.md - 2,
          vertical: RdSpace.sm - 2,
        ),
        child: RdIconView(icon, size: 20, color: color),
      ),
    );
  }
}

class _DownloadIndicator extends ConsumerWidget {
  const _DownloadIndicator();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final queue = ref.watch(downloadsProvider).value ?? const [];
    final live = ref.watch(downloadProgressProvider);
    if (queue.isEmpty) return const SizedBox.shrink();
    var received = BigInt.zero;
    var total = BigInt.zero;
    for (final d in queue) {
      final p = live[d.game.id];
      received += p?.received ?? d.received;
      total += p?.total ?? d.total;
    }
    final fraction = total > BigInt.zero ? received / total : 0.0;
    return GestureDetector(
      onTap: () =>
          ref.read(shellProvider.notifier).selectTab(ShellTab.downloads),
      child: Semantics(
        label: '${queue.length} downloading',
        child: GlassPill(
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.md - 2,
            vertical: RdSpace.sm - 2,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SizedBox(
                width: 18,
                height: 18,
                child: ProgressRing(value: fraction, stroke: 2.5),
              ),
              const SizedBox(width: RdSpace.xs + 2),
              Text('${queue.length}', style: context.text.labelLarge),
            ],
          ),
        ),
      ),
    );
  }
}

class _TitlePill extends StatelessWidget {
  const _TitlePill({this.fallback});

  final String? fallback;

  @override
  Widget build(BuildContext context) {
    final nav = NavRoot.of(context);
    return ValueListenableBuilder<NavFocusInfo>(
      valueListenable: nav.focusInfo,
      builder: (context, info, _) {
        final title = info.label ?? fallback;
        if (title == null) return const SizedBox.shrink();
        return GlassPill(
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.xl,
            vertical: RdSpace.sm,
          ),
          child: AnimatedSwitcher(
            duration: context.motion.fast,
            child: Text(
              title,
              key: ValueKey(title),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.titleMedium,
            ),
          ),
        );
      },
    );
  }
}

class _NetworkIcon extends ConsumerWidget {
  const _NetworkIcon();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final online = ref.watch(statusProvider.select((s) => s.online));
    return RdIconView(
      online ? RdIcons.wifi : RdIcons.wifiOff,
      size: 18,
      color: context.rd.textMuted,
    );
  }
}

class _Clock extends StatefulWidget {
  const _Clock();

  @override
  State<_Clock> createState() => _ClockState();
}

class _ClockState extends State<_Clock> {
  Timer? _timer;
  DateTime _now = DateTime.now();

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(seconds: 15), (_) {
      if (mounted) setState(() => _now = DateTime.now());
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Text(
      formatClock(_now),
      style: context.text.titleSmall?.copyWith(
        fontFeatures: const [FontFeature.tabularFigures()],
      ),
    );
  }
}
