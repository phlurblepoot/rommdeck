import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/section.dart';
import '../widgets/rd_icon_view.dart';

/// Downloads (design 05 §5.5): the queue with live progress, and library
/// roots with free space.
class DownloadsPage extends ConsumerWidget {
  const DownloadsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final queue = ref.watch(downloadsProvider);
    final settings = ref.watch(settingsProvider);
    final shell = ref.read(shellProvider.notifier);
    return NavScope(
      scopeId: const DownloadsRoute().scopeId,
      child: ListView(
        key: const PageStorageKey('downloads/scroll'),
        padding: const EdgeInsets.all(RdSpace.xl),
        children: [
          Text('Downloads', style: context.text.headlineMedium),
          const SizedBox(height: RdSpace.lg),
          SectionHeader(
            'Queue',
            trailing: queue.value == null ? null : '${queue.value!.length}',
          ),
          ...queue.when(
            skipLoadingOnRefresh: true,
            loading: () => [const SizedBox(height: 120, child: PageLoading())],
            error: (e, _) => [
              PageError(
                error: e,
                onRetry: () => ref.invalidate(downloadsProvider),
              ),
            ],
            data: (items) => items.isEmpty
                ? [
                    EmptyState(
                      icon: RdIcons.installed,
                      title: 'Nothing downloading',
                      message:
                          'Games you download from your library appear here.',
                      action: RdButton(
                        id: 'browse',
                        label: 'Browse the library',
                        icon: RdIcons.grid,
                        onPressed: () => shell.selectTab(ShellTab.library),
                      ),
                    ),
                  ]
                : [for (final item in items) _QueueItem(item: item)],
          ),
          const SizedBox(height: RdSpace.xl),
          const SectionHeader('Storage'),
          ...settings.when(
            skipLoadingOnRefresh: true,
            loading: () => [const SizedBox(height: 80, child: PageLoading())],
            error: (e, _) => [
              PageError(
                error: e,
                onRetry: () => ref.invalidate(settingsProvider),
              ),
            ],
            data: (s) => [
              for (final root in s.libraryRoots) RootCard(root: root),
            ],
          ),
        ],
      ),
    );
  }
}

class _QueueItem extends ConsumerWidget {
  const _QueueItem({required this.item});

  final DownloadItem item;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final live = ref.watch(downloadProgressProvider)[item.game.id];
    final received = live?.received ?? item.received;
    final total = live?.total ?? item.total;
    final fraction = total > BigInt.zero ? received / total : 0.0;
    final paused =
        item.state == 'paused' || item.game.install is InstallStatus_Paused;
    final failed = item.state == 'failed';
    final actions = GameActions.of(context);
    final tile = item.game;
    final group = 'dl:${tile.id}';
    final stateLabel = switch (item.state) {
      _ when paused => 'Paused',
      'queued' => 'Waiting',
      'verifying' => 'Checking files',
      'extracting' => 'Unpacking',
      'failed' => 'Failed',
      _ => 'Downloading',
    };
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: Container(
        padding: const EdgeInsets.all(RdSpace.md),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Row(
          children: [
            NavFocusable(
              id: 'dl:${tile.id}',
              group: group,
              label: tile.name,
              color: Color(tile.color),
              confirmLabel: 'Open',
              onConfirm: () => actions.openGame(tile),
              radius: context.radii.md,
              child: SizedBox(
                width: 72,
                height: 72,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(context.radii.md),
                  child: CoverArt(
                    name: tile.name,
                    color: Color(tile.color),
                    coverPath: tile.coverPath,
                    showTitle: false,
                  ),
                ),
              ),
            ),
            const SizedBox(width: RdSpace.lg),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          tile.name,
                          style: context.text.titleMedium,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      Text(
                        '${(fraction * 100).round()}%',
                        style: context.text.titleMedium?.copyWith(
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: RdSpace.sm),
                  ProgressBar(value: fraction, paused: paused),
                  const SizedBox(height: RdSpace.sm),
                  Text(
                    failed
                        ? (item.error ?? 'Download failed')
                        : '$stateLabel · ${formatBytes(received)} of ${formatBytes(total)} · ${tile.platformName}',
                    style: context.text.bodySmall?.copyWith(
                      color: failed ? c.danger : null,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: RdSpace.lg),
            RdIconButton(
              id: 'dl:${tile.id}:toggle',
              group: group,
              icon: paused ? RdIcons.play : RdIcons.pause,
              label: paused ? 'Resume ${tile.name}' : 'Pause ${tile.name}',
              onPressed: () =>
                  paused ? actions.resume(tile.id) : actions.pause(tile.id),
            ),
            const SizedBox(width: RdSpace.sm),
            RdIconButton(
              id: 'dl:${tile.id}:cancel',
              group: group,
              icon: RdIcons.close,
              label: 'Cancel ${tile.name}',
              onPressed: () => actions.cancel(tile.id),
            ),
          ],
        ),
      ),
    );
  }
}

/// A library root with its free space.
class RootCard extends StatelessWidget {
  const RootCard({super.key, required this.root, this.navId});

  final LibraryRootInfo root;
  final String? navId;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final used = root.usedByGames.toDouble();
    final free = root.freeBytes.toDouble();
    final share = used + free <= 0 ? 0.0 : used / (used + free);
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: NavFocusable(
        id: navId ?? 'root:${root.id}',
        label: root.path,
        focusScale: 1.015,
        radius: context.radii.lg,
        child: Container(
          padding: const EdgeInsets.all(RdSpace.lg),
          decoration: BoxDecoration(
            color: c.glassFillStrong.withValues(alpha: 0.5),
            borderRadius: BorderRadius.circular(context.radii.lg),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  RdIconView(RdIcons.folderOpen, color: c.textMuted),
                  const SizedBox(width: RdSpace.sm),
                  Expanded(
                    child: Text(
                      root.path,
                      style: context.text.titleMedium,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: RdSpace.md),
              ProgressBar(value: share < 0.02 && used > 0 ? 0.02 : share),
              const SizedBox(height: RdSpace.sm),
              Text(
                '${formatBytes(root.usedByGames)} used by games · ${formatBytes(root.freeBytes)} free',
                style: context.text.bodySmall,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
