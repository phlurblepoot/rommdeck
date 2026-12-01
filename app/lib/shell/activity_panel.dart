import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/conflict_dialog.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart' show ProgressBar;
import '../widgets/rd_icon_view.dart';
import 'panels.dart';
import 'shell_state.dart';
import 'status_bar.dart' show syncLook;

/// LT: the Activity panel (design 05 §5.1): downloads and the Sync center
/// at a glance.
Future<Object?> showActivityPanel(BuildContext context) => showShellPanel(
  context,
  scopeId: 'panel/activity',
  side: PanelSide.left,
  title: context.l10n.activityTitle,
  icon: RdIcons.history,
  builder: (context, close) => ActivityPanel(close: close),
);

/// The full Sync center (design 05 §5.5): everything waiting, open
/// conflicts, the last sync per game, and Sync now.
Future<Object?> showSyncCenter(BuildContext context) => showShellPanel(
  context,
  scopeId: 'panel/sync-center',
  side: PanelSide.center,
  title: context.l10n.menuSyncCenter,
  icon: RdIcons.sync,
  maxWidth: 720,
  builder: (context, close) => const SyncCenterPanel(),
);

/// How many downloads and waiting saves the Activity panel lists.
const _glance = 3;

class ActivityPanel extends ConsumerWidget {
  const ActivityPanel({super.key, required this.close});

  final void Function([Object? result]) close;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final queue = ref.watch(downloadsProvider).value ?? const [];
    final sync = ref.watch(syncOverviewProvider);
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PanelSection(
          first: true,
          title: l.tabDownloads,
          trailing: queue.isEmpty ? null : '${queue.length}',
          children: [
            if (queue.isEmpty)
              PanelNote(l.activityNothingDownloading, icon: RdIcons.installed)
            else
              for (final item in queue.take(_glance))
                DownloadGlanceRow(item: item),
            PanelButton(
              id: 'activity:downloads',
              label: queue.length > _glance
                  ? l.activityAllDownloads(queue.length)
                  : l.activityOpenDownloads,
              icon: RdIcons.downloads,
              onPressed: () {
                close();
                ref.read(shellProvider.notifier).selectTab(ShellTab.downloads);
              },
            ),
          ],
        ),
        PanelSection(
          title: l.activitySync,
          children: switch (sync) {
            AsyncData(:final value) => [
              SyncSummary(overview: value),
              for (final c in value.conflicts.take(_glance))
                ConflictRow(conflict: c),
              for (final w in value.waiting.take(_glance)) WaitingRow(item: w),
              SyncNowButton(overview: value),
              PanelButton(
                id: 'activity:sync-center',
                label: l.activityOpenSyncCenter,
                icon: RdIcons.sync,
                onPressed: () => close(ShellPanel.syncCenter),
              ),
            ],
            AsyncError(:final error) => [
              PanelNote(
                l.syncUnavailable(describeError(error)),
                icon: RdIcons.error,
              ),
            ],
            _ => [PanelNote(l.syncChecking, icon: RdIcons.hourglass)],
          },
        ),
      ],
    );
  }
}

/// The full Sync center.
class SyncCenterPanel extends ConsumerWidget {
  const SyncCenterPanel({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final sync = ref.watch(syncOverviewProvider);
    final value = sync.value;
    final l = context.l10n;
    if (value == null) {
      return sync.hasError
          ? PanelNote(l.syncUnavailable(describeError(sync.error!)))
          : PanelNote(l.syncChecking, icon: RdIcons.hourglass);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SyncSummary(overview: value),
        SyncNowButton(overview: value, autofocus: true),
        if (value.conflicts.isNotEmpty)
          PanelSection(
            title: l.syncConflicts,
            trailing: '${value.conflicts.length}',
            children: [
              for (final c in value.conflicts) ConflictRow(conflict: c),
            ],
          ),
        PanelSection(
          title: l.syncWaitingTitle,
          trailing: value.waiting.isEmpty ? null : '${value.waiting.length}',
          children: [
            if (value.waiting.isEmpty)
              PanelNote(l.syncNothingWaiting, icon: RdIcons.synced)
            else
              for (final w in value.waiting) WaitingRow(item: w),
          ],
        ),
        PanelSection(
          title: l.syncLastSynced,
          children: [
            if (value.recent.isEmpty)
              PanelNote(l.syncNoneYet, icon: RdIcons.history)
            else
              for (final r in value.recent)
                PanelRow(
                  id: 'sync:recent:${r.gameId}',
                  title: r.gameName,
                  subtitle: formatSyncTime(l, r.at),
                  icon: RdIcons.synced,
                  iconColor: context.rd.success,
                ),
          ],
        ),
      ],
    );
  }
}

/// "Today, 18:20", "Yesterday, 09:12" or a date, in local time.
String formatSyncTime(AppLocalizations l, String? iso) {
  if (iso == null) return l.formatNever;
  final t = DateTime.tryParse(iso)?.toLocal();
  if (t == null) return iso;
  return l.formatDateAndTime(formatRelative(l, iso), formatClock(l, t));
}

/// The sync state in words, with the last sync.
class SyncSummary extends StatelessWidget {
  const SyncSummary({super.key, required this.overview});

  final SyncOverview overview;

  @override
  Widget build(BuildContext context) {
    final (icon, color, _) = syncLook(context, overview.state);
    final waiting = overview.waiting.length;
    final conflicts = overview.conflicts.length;
    final l = context.l10n;
    final headline = switch (overview.state) {
      SyncState.synced => l.syncHeadlineSynced,
      SyncState.syncing => l.syncHeadlineSyncing,
      SyncState.waiting => l.syncHeadlineWaiting(waiting),
      SyncState.offline =>
        waiting == 0
            ? l.syncStateOffline
            : l.syncHeadlineOfflineWaiting(waiting),
      SyncState.conflict => l.syncHeadlineConflicts(conflicts),
    };
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.sm),
      child: Row(
        children: [
          RdIconView(icon, color: color, size: 26),
          const SizedBox(width: RdSpace.md),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(headline, style: context.text.titleMedium),
                Text(
                  l.syncLastSync(formatSyncTime(l, overview.lastSync)),
                  style: context.text.bodySmall?.copyWith(
                    color: context.rd.textMuted,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// "Sync now": runs the core's reconcile. Off while offline or syncing.
class SyncNowButton extends ConsumerWidget {
  const SyncNowButton({
    super.key,
    required this.overview,
    this.autofocus = false,
  });

  final SyncOverview overview;
  final bool autofocus;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final container = ProviderScope.containerOf(context, listen: false);
    return PanelButton(
      id: 'sync:now',
      label: overview.syncing
          ? context.l10n.syncHeadlineSyncing
          : context.l10n.syncNow,
      icon: RdIcons.refresh,
      primary: overview.canSyncNow && overview.waiting.isNotEmpty,
      autofocus: autofocus,
      onPressed: overview.canSyncNow
          ? () async {
              try {
                await container.read(bridgeProvider).syncNow();
              } catch (e) {
                container
                    .read(toastProvider.notifier)
                    .showText(
                      NoticeLevel.error,
                      (l) => l.errorCouldNotSync(describeError(e)),
                    );
              }
              container.invalidate(syncOverviewProvider);
            }
          : null,
    );
  }
}

/// An open conflict; Confirm asks how to resolve it.
class ConflictRow extends StatelessWidget {
  const ConflictRow({super.key, required this.conflict});

  final ConflictInfo conflict;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final other = conflict.server.device ?? l.syncAnotherDevice;
    return PanelRow(
      id: 'sync:conflict:${conflict.id}',
      title: conflict.gameName,
      subtitle: l.syncConflictSubtitle(other),
      icon: RdIcons.syncProblem,
      iconColor: context.rd.danger,
      confirmLabel: l.syncResolve,
      trailing: Text(
        l.syncResolve,
        style: context.text.labelLarge?.copyWith(color: context.rd.danger),
      ),
      onPressed: () => resolveFromSyncCenter(context, conflict),
    );
  }
}

/// Asks about [conflict] and answers it without launching the game.
Future<void> resolveFromSyncCenter(
  BuildContext context,
  ConflictInfo conflict,
) async {
  final container = ProviderScope.containerOf(context, listen: false);
  // Asked here, no game is about to start: no "Play without syncing".
  final asked = ConflictInfo(
    id: conflict.id,
    gameId: conflict.gameId,
    gameName: conflict.gameName,
    slot: conflict.slot,
    local: conflict.local,
    server: conflict.server,
    context: 'background',
  );
  final choice = await showConflictDialog(context, asked);
  if (choice == null || choice == ConflictChoiceDto.playWithoutSync) return;
  try {
    await container
        .read(bridgeProvider)
        .resolveSyncConflict(conflict.id, choice);
  } catch (e) {
    container
        .read(toastProvider.notifier)
        .showText(
          NoticeLevel.error,
          (l) => l.errorCouldNotResolveConflict(describeError(e)),
        );
  }
  container.invalidate(pendingConflictsProvider);
  container.invalidate(gameDetailProvider(conflict.gameId));
  container.invalidate(syncOverviewProvider);
}

/// A game whose saves wait, and why.
class WaitingRow extends StatelessWidget {
  const WaitingRow({super.key, required this.item});

  final SyncWaitingItem item;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final reason = syncWaitReasonText(l, item.reason, item.detail);
    final (icon, color) = switch (item.reason) {
      SyncWaitReason.upload => (RdIcons.upload, c.warning),
      SyncWaitReason.offline => (RdIcons.cloudOff, c.textMuted),
      SyncWaitReason.retry => (RdIcons.refresh, c.warning),
      SyncWaitReason.reconnect => (RdIcons.key, c.danger),
      SyncWaitReason.unreadable => (RdIcons.folder, c.danger),
    };
    return PanelRow(
      id: 'sync:waiting:${item.gameId}',
      title: item.gameName,
      subtitle: item.since == null
          ? reason
          : l.syncWaitingSince(reason, formatSyncTime(l, item.since)),
      icon: icon,
      iconColor: color,
    );
  }
}

/// A download at a glance: progress, and Confirm pauses or resumes it.
class DownloadGlanceRow extends ConsumerWidget {
  const DownloadGlanceRow({super.key, required this.item});

  final DownloadItem item;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final live = ref.watch(downloadProgressProvider)[item.game.id];
    final received = live?.received ?? item.received;
    final total = live?.total ?? item.total;
    final fraction = total > BigInt.zero ? received / total : 0.0;
    final paused =
        item.state == DownloadState.paused ||
        item.game.install is InstallStatus_Paused;
    final failed = item.state == DownloadState.failed;
    final actions = GameActions.of(context);
    final tile = item.game;
    final l = context.l10n;
    final state = switch (item.state) {
      _ when paused => l.downloadStatePaused,
      DownloadState.failed =>
        item.error == null
            ? l.downloadStateFailed
            : downloadFailureText(l, item.error!),
      DownloadState.downloading => l.downloadProgress(
        (fraction * 100).round(),
        formatBytes(l, received),
        formatBytes(l, total),
      ),
      final s => downloadStateText(l, s),
    };
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.sm),
      child: NavFocusable(
        id: 'activity:dl:${tile.id}',
        label: tile.name,
        semanticLabel: a11yList(l, [tile.name, state]),
        color: Color(tile.color),
        confirmLabel: failed ? null : (paused ? l.hintResume : l.hintPause),
        onConfirm: failed
            ? null
            : () => paused ? actions.resume(tile.id) : actions.pause(tile.id),
        focusScale: 1.02,
        radius: context.radii.lg,
        child: panelInk(
          Container(
            padding: const EdgeInsets.all(RdSpace.md),
            decoration: BoxDecoration(
              color: c.chip.withValues(alpha: c.chip.a * 0.7),
              borderRadius: BorderRadius.circular(context.radii.lg),
            ),
            child: Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        tile.name,
                        style: context.text.titleSmall,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      const SizedBox(height: RdSpace.xs + 2),
                      ProgressBar(value: fraction, paused: paused, height: 6),
                      const SizedBox(height: RdSpace.xs + 2),
                      Text(
                        state,
                        style: context.text.bodySmall?.copyWith(
                          color: failed ? c.danger : c.textMuted,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ],
                  ),
                ),
                if (!failed) ...[
                  const SizedBox(width: RdSpace.md),
                  MouseRegion(
                    cursor: SystemMouseCursors.click,
                    child: GestureDetector(
                      onTap: () => paused
                          ? actions.resume(tile.id)
                          : actions.pause(tile.id),
                      child: Semantics(
                        button: true,
                        label: paused
                            ? l.downloadResumeGame(tile.name)
                            : l.downloadPauseGame(tile.name),
                        child: Container(
                          width: 36,
                          height: 36,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: c.chip,
                          ),
                          child: RdIconView(
                            paused ? RdIcons.play : RdIcons.pause,
                            size: 18,
                            color: c.text,
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
