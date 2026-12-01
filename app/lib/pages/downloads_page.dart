import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../downloads/downloads_state.dart';
import '../nav/nav_widgets.dart';
import '../shell/quick_menu.dart';
import '../shell/shell_state.dart';
import '../sound/ui_sounds.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';

/// Downloads (design 05 §5.5): the queue with live progress, speed and
/// time left, pause, resume and cancel, and the waiting games reordered by
/// grabbing one (A on its handle, then Up and Down, or a drag); installed
/// games grouped by library folder with their sizes and the folder's free
/// space; and "Free up space". The core keeps every order.
class DownloadsPage extends ConsumerStatefulWidget {
  const DownloadsPage({super.key});

  @override
  ConsumerState<DownloadsPage> createState() => _DownloadsPageState();
}

/// A waiting row's height and the gap under it: rows slide by this much.
/// The height grows with the text scale (05 §5.10): 84 at 1×, room for
/// the name and its detail line at larger sizes.
double _rowHeight(BuildContext context) =>
    44 + MediaQuery.textScalerOf(context).scale(40);
const double _rowGap = RdSpace.md;
double _rowExtent(BuildContext context) => _rowHeight(context) + _rowGap;

/// Installed games shown per folder before "Show all".
const int _foldedGames = 6;

String _moveId(int game) => 'dl:$game:move';

class _DownloadsPageState extends ConsumerState<DownloadsPage> {
  final QueueReorder _reorder = QueueReorder();
  final Set<String> _expanded = {};

  @override
  void dispose() {
    _reorder.dispose();
    super.dispose();
  }

  UiSounds get _sounds => ref.read(uiSoundsProvider);

  List<int> _waitingIds() {
    final queue = ref.read(downloadsProvider).value ?? const [];
    return [for (final d in QueueParts.of(queue).waiting) d.game.id];
  }

  /// A on a waiting game's handle: pick it up, or put it down.
  void _toggleGrab(int game) {
    if (_reorder.grabbed == game) {
      _place();
    } else {
      _reorder.pickUp(_waitingIds(), game);
      _sounds.play(UiSound.editPickup);
    }
  }

  void _place() {
    final move = _reorder.place();
    _sounds.play(UiSound.editPlace);
    if (move != null) unawaited(_commit(move.game, move.position));
  }

  Future<void> _commit(int game, int position) async {
    try {
      await ref.read(bridgeProvider).downloadMove(game, position);
    } catch (e) {
      if (mounted) {
        ref
            .read(toastProvider.notifier)
            .showText(
              NoticeLevel.error,
              (l) => l.errorCouldNotMoveDownload(describeError(e)),
            );
      }
    }
    if (!mounted) return;
    ref.invalidate(downloadsProvider);
    try {
      await ref.read(downloadsProvider.future);
    } catch (_) {
      // The page shows the error.
    }
    if (mounted) _reorder.settled();
  }

  /// While a game is grabbed, Up and Down move it and B puts it back.
  bool _onCommand(NavCommand command) {
    final grabbed = _reorder.grabbed;
    if (grabbed == null) return false;
    switch (command) {
      case NavCommand.up || NavCommand.down:
        if (_reorder.move(command == NavCommand.up ? -1 : 1)) {
          _keepFocus(grabbed);
        }
        return true;
      case NavCommand.left || NavCommand.right:
        return true;
      case NavCommand.back:
        _reorder.cancel();
        _keepFocus(grabbed);
        return true;
      default:
        return false;
    }
  }

  /// Keep the moving row's handle focused and on screen as it slides.
  void _keepFocus(int game) {
    final nav = ref.read(navControllerProvider);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) nav.focusId(_moveId(game));
    });
  }

  @override
  Widget build(BuildContext context) {
    final queue = ref.watch(downloadsProvider);
    final storage = ref.watch(storageProvider);
    return NavScope(
      scopeId: const DownloadsRoute().scopeId,
      onCommand: _onCommand,
      child: QuickMenuSource(
        title: context.l10n.tabDownloads,
        builder: _menu,
        child: ListenableBuilder(
          listenable: _reorder,
          builder: (context, _) => ShellHintScope(
            hints: _reorder.grabbed == null
                ? const []
                : [ShellHint(NavCommand.up, context.l10n.homeEditMove)],
            child: ListView(
              key: const PageStorageKey('downloads/scroll'),
              padding: const EdgeInsets.all(RdSpace.xl),
              children: [
                _Header(queue: queue.value),
                const SizedBox(height: RdSpace.lg),
                SectionHeader(
                  context.l10n.downloadsQueue,
                  trailing: queue.value == null
                      ? null
                      : '${queue.value!.length}',
                ),
                ..._queue(context, queue),
                const SizedBox(height: RdSpace.xl),
                SectionHeader(context.l10n.downloadsStorage),
                ..._storage(context, storage),
              ],
            ),
          ),
        ),
      ),
    );
  }

  List<QuickMenuSection> _menu(BuildContext context, WidgetRef ref) {
    final queue = ref.watch(downloadsProvider).value ?? const [];
    final actions = GameActions.of(this.context);
    final parts = QueueParts.of(queue);
    final pausable = [
      ...parts.running,
      ...parts.waiting.where((d) => d.state == DownloadState.queued),
    ];
    final resumable = queue.where(
      (d) => d.state == DownloadState.paused || d.state == DownloadState.failed,
    );
    final l = context.l10n;
    return [
      QuickMenuSection(l.downloadsQueue, [
        QuickMenuAction(
          id: 'pause-all',
          label: l.downloadsPauseAll,
          icon: RdIcons.pause,
          enabled: pausable.isNotEmpty,
          onSelected: () {
            for (final d in pausable) {
              actions.pause(d.game.id);
            }
          },
        ),
        QuickMenuAction(
          id: 'resume-all',
          label: l.downloadsResumeAll,
          icon: RdIcons.play,
          enabled: resumable.isNotEmpty,
          onSelected: () {
            for (final d in resumable) {
              actions.resume(d.game.id);
            }
          },
        ),
      ]),
      QuickMenuSection(l.downloadsSpace, [
        QuickMenuAction(
          id: 'free-space',
          label: l.freeSpaceTitle,
          icon: RdIcons.sdCard,
          onSelected: () =>
              ref.read(shellProvider.notifier).push(const FreeSpaceRoute()),
        ),
      ]),
    ];
  }

  List<Widget> _queue(
    BuildContext context,
    AsyncValue<List<DownloadItem>> queue,
  ) {
    return queue.when(
      skipLoadingOnRefresh: true,
      loading: () => [const SizedBox(height: 120, child: PageLoading())],
      error: (e, _) => [
        PageError(error: e, onRetry: () => ref.invalidate(downloadsProvider)),
      ],
      data: (items) {
        if (items.isEmpty) {
          return [
            EmptyState(
              icon: RdIcons.installed,
              title: context.l10n.activityNothingDownloading,
              message: context.l10n.downloadsEmptyMessage,
              action: RdButton(
                id: 'browse',
                label: context.l10n.downloadsBrowse,
                icon: RdIcons.grid,
                onPressed: () => ref
                    .read(shellProvider.notifier)
                    .selectTab(ShellTab.library),
              ),
            ),
          ];
        }
        final parts = QueueParts.of(items);
        final byId = {for (final d in parts.waiting) d.game.id: d};
        final order = _reorder.arrange(byId.keys.toList());
        return [
          for (final d in parts.running) _RunningCard(item: d),
          if (order.isNotEmpty) ...[
            _SubHeader(
              parts.running.isEmpty
                  ? context.l10n.downloadStateQueued
                  : context.l10n.downloadsUpNext,
              note: order.length > 1 ? context.l10n.downloadsReorderNote : null,
            ),
            SizedBox(
              height: order.length * _rowExtent(context),
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  // The grabbed row last, so it slides over the others.
                  for (final id in [
                    ...order.where((id) => id != _reorder.grabbed),
                    ...order.where((id) => id == _reorder.grabbed),
                  ])
                    AnimatedPositioned(
                      key: ValueKey('waiting:$id'),
                      duration: context.motion.medium,
                      curve: context.motion.curve,
                      left: 0,
                      right: 0,
                      top: order.indexOf(id) * _rowExtent(context),
                      height: _rowHeight(context),
                      child: _WaitingRow(
                        item: byId[id]!,
                        position: order.indexOf(id) + 1,
                        grabbed: _reorder.grabbed == id,
                        moving: _reorder.grabbed != null,
                        onHandle: () => _toggleGrab(id),
                        onDragStart: () {
                          if (_reorder.grabbed != id) _toggleGrab(id);
                        },
                        onDragTo: (delta) {
                          if (_reorder.move(delta)) {
                            _sounds.play(UiSound.navigate);
                          }
                        },
                        onDragEnd: () {
                          if (_reorder.grabbed == id) _place();
                        },
                      ),
                    ),
                ],
              ),
            ),
          ],
          if (parts.failed.isNotEmpty) ...[
            _SubHeader(context.l10n.downloadStateFailed),
            for (final d in parts.failed) _FailedRow(item: d),
          ],
        ];
      },
    );
  }

  List<Widget> _storage(
    BuildContext context,
    AsyncValue<StorageOverview> storage,
  ) {
    return storage.when(
      skipLoadingOnRefresh: true,
      loading: () => [const SizedBox(height: 80, child: PageLoading())],
      error: (e, _) => [
        PageError(error: e, onRetry: () => ref.invalidate(storageProvider)),
      ],
      data: (s) {
        final l = context.l10n;
        final groups = [
          for (final r in s.roots)
            (
              id: 'root:${r.root.id}',
              title: storageRootName(l, r),
              subtitle: r.volume == null ? null : r.root.path,
              icon: r.volume == StorageVolume.sdCard
                  ? RdIcons.sdCard
                  : RdIcons.devices,
              root: r.root as LibraryRootInfo?,
              games: r.games,
            ),
          if (s.elsewhere.isNotEmpty)
            (
              id: 'root:elsewhere',
              title: l.downloadsFoundInPlace,
              subtitle: l.downloadsFoundInPlaceNote,
              icon: RdIcons.link,
              root: null,
              games: s.elsewhere,
            ),
        ];
        if (groups.isEmpty) {
          return [
            EmptyState(
              icon: RdIcons.folder,
              title: l.downloadsNoFolderTitle,
              message: l.downloadsNoFolderMessage,
            ),
          ];
        }
        return [
          for (final g in groups)
            _RootSection(
              navId: g.id,
              title: g.title,
              subtitle: g.subtitle,
              icon: g.icon,
              root: g.root,
              games: g.games,
              expanded: _expanded.contains(g.id),
              onExpand: () => setState(() => _expanded.add(g.id)),
            ),
        ];
      },
    );
  }
}

// ---------- Header ----------

class _Header extends ConsumerWidget {
  const _Header({required this.queue});

  final List<DownloadItem>? queue;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final live = ref.watch(downloadProgressProvider);
    final items = queue ?? const [];
    final parts = QueueParts.of(items);
    var left = BigInt.zero;
    for (final d in [...parts.running, ...parts.waiting]) {
      final p = live[d.game.id];
      final received = p?.received ?? d.received;
      final total = p?.total ?? d.total;
      if (total > received) left += total - received;
    }
    final l = context.l10n;
    final summary = [
      if (parts.running.isNotEmpty)
        l.downloadsCountDownloading(parts.running.length),
      if (parts.waiting.isNotEmpty)
        l.downloadsCountWaiting(parts.waiting.length),
      if (parts.failed.isNotEmpty) l.downloadsCountFailed(parts.failed.length),
      if (left > BigInt.zero) l.downloadsToGo(formatBytes(l, left)),
    ].join(' · ');
    return Wrap(
      alignment: WrapAlignment.spaceBetween,
      crossAxisAlignment: WrapCrossAlignment.center,
      runSpacing: RdSpace.md,
      spacing: RdSpace.lg,
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(l.tabDownloads, style: context.text.headlineMedium),
            if (summary.isNotEmpty)
              Text(
                summary,
                style: context.text.bodyMedium?.copyWith(color: c.textMuted),
              ),
          ],
        ),
        RdButton(
          id: 'free-space',
          label: l.freeSpaceTitle,
          icon: RdIcons.sdCard,
          onPressed: () =>
              ref.read(shellProvider.notifier).push(const FreeSpaceRoute()),
        ),
      ],
    );
  }
}

class _SubHeader extends StatelessWidget {
  const _SubHeader(this.title, {this.note});

  final String title;
  final String? note;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        RdSpace.xs,
        RdSpace.sm,
        RdSpace.xs,
        RdSpace.md,
      ),
      child: Wrap(
        spacing: RdSpace.md,
        crossAxisAlignment: WrapCrossAlignment.end,
        children: [
          Semantics(
            header: true,
            child: Text(
              title.toUpperCase(),
              semanticsLabel: title,
              style: context.text.labelMedium?.copyWith(
                color: c.textMuted,
                letterSpacing: 1.2,
              ),
            ),
          ),
          if (note != null)
            Text(
              note!,
              style: context.text.bodySmall?.copyWith(color: c.textFaint),
            ),
        ],
      ),
    );
  }
}

// ---------- Queue rows ----------

/// The row's surface: the theme's strong glass fill, lifted with the focus
/// glow while it is being moved.
class _RowSurface extends StatelessWidget {
  const _RowSurface({required this.child, this.lifted = false, this.height});

  final Widget child;
  final bool lifted;
  final double? height;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final radius = BorderRadius.circular(context.radii.lg);
    return AnimatedScale(
      scale: lifted && !context.reduceMotion ? 1.02 : 1,
      duration: context.motion.fast,
      curve: context.motion.curve,
      child: AnimatedContainer(
        duration: context.motion.fast,
        height: height,
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.md,
          vertical: RdSpace.sm + 2,
        ),
        decoration: BoxDecoration(
          color: lifted
              ? c.glassFillStrong
              : c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: radius,
          border: Border.all(
            color: lifted ? c.accentColor : Colors.transparent,
            width: 2,
          ),
          boxShadow: lifted
              ? [
                  BoxShadow(
                    color: c.focusGlow,
                    blurRadius: 24,
                    offset: const Offset(0, 8),
                  ),
                ]
              : null,
        ),
        child: child,
      ),
    );
  }
}

class _Cover extends StatelessWidget {
  const _Cover({
    required this.tile,
    required this.size,
    this.navId,
    this.group,
  });

  final GameTile tile;
  final double size;
  final String? navId;
  final String? group;

  @override
  Widget build(BuildContext context) {
    final art = SizedBox(
      width: size,
      height: size,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(context.radii.md),
        child: CoverArt(
          name: tile.name,
          color: Color(tile.color),
          coverPath: tile.coverPath,
          showTitle: false,
        ),
      ),
    );
    if (navId == null) return art;
    return NavFocusable(
      id: navId!,
      group: group,
      label: tile.name,
      semanticLabel: context.l10n.downloadsOpenGame(tile.name),
      color: Color(tile.color),
      confirmLabel: context.l10n.hintOpen,
      onConfirm: () => GameActions.of(context).openGame(tile),
      radius: context.radii.md,
      child: art,
    );
  }
}

/// Name and a line of detail under it.
class _Titles extends StatelessWidget {
  const _Titles({
    required this.title,
    required this.detail,
    this.detailColor,
    this.trailing,
  });

  final String title;
  final String detail;
  final Color? detailColor;
  final String? trailing;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                title,
                style: context.text.titleMedium,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
            if (trailing != null)
              Text(
                trailing!,
                style: context.text.titleSmall?.copyWith(
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
          ],
        ),
        const SizedBox(height: RdSpace.xxs),
        Text(
          detail,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: context.text.bodySmall?.copyWith(
            color: detailColor ?? c.textMuted,
          ),
        ),
      ],
    );
  }
}

/// A download in progress: progress, speed and time left.
class _RunningCard extends ConsumerWidget {
  const _RunningCard({required this.item});

  final DownloadItem item;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final live = ref.watch(downloadProgressProvider)[item.game.id];
    final received = live?.received ?? item.received;
    final total = live?.total ?? item.total;
    final rate = live?.bytesPerSec ?? item.bytesPerSec;
    final eta = live?.etaSecs ?? item.etaSecs;
    final fraction = total > BigInt.zero ? received / total : 0.0;
    final actions = GameActions.of(context);
    final tile = item.game;
    final group = 'dl:${tile.id}';
    final l = context.l10n;
    final stage = switch (item.state) {
      DownloadState.verifying ||
      DownloadState.extracting => downloadStateText(l, item.state),
      _ => l.downloadStateDownloading,
    };
    final downloading = item.state == DownloadState.downloading;
    final detail = [
      l.downloadsStageProgress(
        stage,
        formatBytes(l, received),
        formatBytes(l, total),
      ),
      if (rate != null && downloading) formatRate(l, rate),
      if (eta != null && downloading)
        l.downloadsTimeLeft(formatTimeLeft(l, eta)),
    ].join(' · ');
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: _RowSurface(
        child: Row(
          children: [
            _Cover(tile: tile, size: 64, navId: 'dl:${tile.id}', group: group),
            const SizedBox(width: RdSpace.lg),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _Titles(
                    title: tile.name,
                    detail: '${tile.platformName} · $detail',
                    trailing: l.batteryPercent((fraction * 100).floor()),
                  ),
                  const SizedBox(height: RdSpace.sm),
                  ProgressBar(value: fraction),
                ],
              ),
            ),
            const SizedBox(width: RdSpace.lg),
            RdIconButton(
              id: 'dl:${tile.id}:toggle',
              group: group,
              icon: RdIcons.pause,
              label: l.downloadPauseGame(tile.name),
              onPressed: () => actions.pause(tile.id),
            ),
            const SizedBox(width: RdSpace.sm),
            RdIconButton(
              id: 'dl:${tile.id}:cancel',
              group: group,
              icon: RdIcons.close,
              label: l.downloadsCancelGame(tile.name),
              onPressed: () => actions.cancel(tile.id),
            ),
          ],
        ),
      ),
    );
  }
}

/// A queued or paused game: its place in line, a handle to move it,
/// pause or resume, and cancel.
class _WaitingRow extends StatelessWidget {
  const _WaitingRow({
    required this.item,
    required this.position,
    required this.grabbed,
    required this.moving,
    required this.onHandle,
    required this.onDragStart,
    required this.onDragTo,
    required this.onDragEnd,
  });

  final DownloadItem item;
  final int position;
  final bool grabbed;

  /// Some row is being moved (this one or another).
  final bool moving;
  final VoidCallback onHandle;
  final VoidCallback onDragStart;
  final ValueChanged<int> onDragTo;
  final VoidCallback onDragEnd;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final tile = item.game;
    final group = 'dl:${tile.id}';
    final paused = item.state == DownloadState.paused;
    final actions = GameActions.of(context);
    final l = context.l10n;
    final fraction = item.total > BigInt.zero
        ? item.received / item.total
        : 0.0;
    final detail = paused
        ? l.downloadsPausedAt(
            (fraction * 100).floor(),
            formatBytes(l, item.total),
          )
        : l.downloadsWaitingSize(formatBytes(l, item.total));
    return _RowSurface(
      lifted: grabbed,
      height: _rowHeight(context),
      child: Row(
        children: [
          _MoveHandle(
            id: _moveId(tile.id),
            group: group,
            name: tile.name,
            grabbed: grabbed,
            onPressed: onHandle,
            onDragStart: onDragStart,
            onDragTo: onDragTo,
            onDragEnd: onDragEnd,
          ),
          const SizedBox(width: RdSpace.md),
          SizedBox(
            width: 28,
            child: Text(
              '$position',
              textAlign: TextAlign.center,
              style: context.text.titleMedium?.copyWith(
                color: grabbed ? c.accentColor : c.textFaint,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ),
          const SizedBox(width: RdSpace.sm),
          _Cover(
            tile: tile,
            size: 56,
            navId: moving ? null : 'dl:${tile.id}',
            group: group,
          ),
          const SizedBox(width: RdSpace.lg),
          Expanded(
            child: _Titles(
              title: tile.name,
              detail: '${tile.platformName} · $detail',
            ),
          ),
          const SizedBox(width: RdSpace.lg),
          if (!moving) ...[
            RdIconButton(
              id: 'dl:${tile.id}:toggle',
              group: group,
              icon: paused ? RdIcons.play : RdIcons.pause,
              label: paused
                  ? l.downloadResumeGame(tile.name)
                  : l.downloadPauseGame(tile.name),
              onPressed: () =>
                  paused ? actions.resume(tile.id) : actions.pause(tile.id),
            ),
            const SizedBox(width: RdSpace.sm),
            RdIconButton(
              id: 'dl:${tile.id}:cancel',
              group: group,
              icon: RdIcons.close,
              label: l.downloadsCancelGame(tile.name),
              onPressed: () => actions.cancel(tile.id),
            ),
          ],
        ],
      ),
    );
  }
}

/// The grip a waiting row moves by: A picks the row up and puts it down;
/// a drag moves it directly. The drag detector is inside the focusable, so
/// the raised copy a focused handle draws drags too.
class _MoveHandle extends StatelessWidget {
  const _MoveHandle({
    required this.id,
    required this.group,
    required this.name,
    required this.grabbed,
    required this.onPressed,
    required this.onDragStart,
    required this.onDragTo,
    required this.onDragEnd,
  });

  static const double size = 44;

  final String id;
  final String group;
  final String name;
  final bool grabbed;
  final VoidCallback onPressed;
  final VoidCallback onDragStart;
  final ValueChanged<int> onDragTo;
  final VoidCallback onDragEnd;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final color = grabbed ? c.accentColor : c.text;
    return NavFocusable(
      id: id,
      group: group,
      label: grabbed
          ? context.l10n.downloadsPlaceGame(name)
          : context.l10n.downloadsMoveGame(name),
      confirmLabel: grabbed
          ? context.l10n.downloadsPlace
          : context.l10n.homeEditMove,
      onConfirm: onPressed,
      focusScale: 1.1,
      radius: size / 2,
      child: _DragHandle(
        onDragStart: onDragStart,
        onDragTo: onDragTo,
        onDragEnd: onDragEnd,
        child: Container(
          width: size,
          height: size,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: grabbed ? color.withValues(alpha: 0.16) : c.chip,
          ),
          child: RdIconView(RdIcons.sort, color: color, size: size * 0.5),
        ),
      ),
    );
  }
}

/// Dragging the handle up or down moves the row a place for each row
/// height it travels.
class _DragHandle extends StatefulWidget {
  const _DragHandle({
    required this.child,
    required this.onDragStart,
    required this.onDragTo,
    required this.onDragEnd,
  });

  final Widget child;
  final VoidCallback onDragStart;
  final ValueChanged<int> onDragTo;
  final VoidCallback onDragEnd;

  @override
  State<_DragHandle> createState() => _DragHandleState();
}

class _DragHandleState extends State<_DragHandle> {
  double _travel = 0;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.grab,
      child: GestureDetector(
        onVerticalDragStart: (_) {
          _travel = 0;
          widget.onDragStart();
        },
        onVerticalDragUpdate: (d) {
          _travel += d.delta.dy;
          while (_travel.abs() >= _rowExtent(context) / 2) {
            final step = _travel.sign.toInt();
            widget.onDragTo(step);
            _travel -= step * _rowExtent(context);
          }
        },
        onVerticalDragEnd: (_) => widget.onDragEnd(),
        onVerticalDragCancel: widget.onDragEnd,
        child: widget.child,
      ),
    );
  }
}

class _FailedRow extends StatelessWidget {
  const _FailedRow({required this.item});

  final DownloadItem item;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final tile = item.game;
    final group = 'dl:${tile.id}';
    final actions = GameActions.of(context);
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.md),
      child: _RowSurface(
        height: _rowHeight(context),
        child: Row(
          children: [
            RdIconView(RdIcons.warning, color: c.danger),
            const SizedBox(width: RdSpace.md),
            _Cover(tile: tile, size: 56, navId: 'dl:${tile.id}', group: group),
            const SizedBox(width: RdSpace.lg),
            Expanded(
              child: _Titles(
                title: tile.name,
                detail: item.error == null
                    ? l.downloadFailureUnknown
                    : downloadFailureText(l, item.error!),
                detailColor: c.danger,
              ),
            ),
            const SizedBox(width: RdSpace.lg),
            RdIconButton(
              id: 'dl:${tile.id}:retry',
              group: group,
              icon: RdIcons.refresh,
              label: l.downloadsRetryGame(tile.name),
              onPressed: () => actions.resume(tile.id),
            ),
            const SizedBox(width: RdSpace.sm),
            RdIconButton(
              id: 'dl:${tile.id}:cancel',
              group: group,
              icon: RdIcons.close,
              label: l.downloadsRemoveGame(tile.name),
              onPressed: () => actions.cancel(tile.id),
            ),
          ],
        ),
      ),
    );
  }
}

// ---------- Storage ----------

/// A library folder: its free space, what its games use, and the games,
/// largest first.
class _RootSection extends StatelessWidget {
  const _RootSection({
    required this.navId,
    required this.title,
    required this.icon,
    required this.root,
    required this.games,
    required this.expanded,
    required this.onExpand,
    this.subtitle,
  });

  final String navId;
  final String title;
  final String? subtitle;
  final IconData icon;

  /// None for games found in place.
  final LibraryRootInfo? root;
  final List<InstalledGame> games;
  final bool expanded;
  final VoidCallback onExpand;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final used = games.fold<int>(0, (sum, g) => sum + g.sizeBytes.toInt());
    final free = root?.freeBytes.toInt();
    final shown = expanded ? games : games.take(_foldedGames).toList();
    final l = context.l10n;
    final usage = [
      l.downloadsUsedIn(formatBytesInt(l, used), games.length),
      if (free != null) l.downloadsFree(formatBytesInt(l, free)),
    ].join(' · ');
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.lg),
      child: Container(
        padding: const EdgeInsets.all(RdSpace.lg),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(context.radii.lg),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                RdIconView(icon, color: c.accentColor),
                const SizedBox(width: RdSpace.md),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        title,
                        style: context.text.titleMedium,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      if (subtitle != null)
                        Text(
                          subtitle!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: context.text.bodySmall?.copyWith(
                            color: c.textFaint,
                          ),
                        ),
                    ],
                  ),
                ),
                const SizedBox(width: RdSpace.md),
                Flexible(
                  child: Text(
                    usage,
                    textAlign: TextAlign.end,
                    style: context.text.bodySmall?.copyWith(color: c.textMuted),
                  ),
                ),
              ],
            ),
            if (free != null) ...[
              const SizedBox(height: RdSpace.md),
              _UsageBar(used: used, free: free),
            ],
            if (games.isEmpty)
              Padding(
                padding: const EdgeInsets.only(top: RdSpace.md),
                child: Text(
                  l.downloadsNoGamesHere,
                  style: context.text.bodyMedium?.copyWith(color: c.textMuted),
                ),
              )
            else ...[
              const SizedBox(height: RdSpace.md),
              for (final g in shown) _InstalledRow(game: g, group: navId),
              if (shown.length < games.length)
                Align(
                  alignment: Alignment.centerLeft,
                  child: Padding(
                    padding: const EdgeInsets.only(top: RdSpace.sm),
                    child: RdButton(
                      id: '$navId:all',
                      group: navId,
                      label: l.downloadsShowAll(games.length),
                      icon: RdIcons.list,
                      kind: RdButtonKind.ghost,
                      onPressed: onExpand,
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

/// What the folder's games use against its free space.
class _UsageBar extends StatelessWidget {
  const _UsageBar({required this.used, required this.free});

  final int used;
  final int free;

  @override
  Widget build(BuildContext context) {
    final all = used + free;
    final share = all <= 0 ? 0.0 : used / all;
    return ProgressBar(value: share < 0.02 && used > 0 ? 0.02 : share);
  }
}

class _InstalledRow extends StatelessWidget {
  const _InstalledRow({required this.game, required this.group});

  final InstalledGame game;
  final String group;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final tile = game.game;
    final played = game.lastPlayed == null
        ? l.formatNotPlayedYet
        : l.downloadsPlayedWhen(formatWhen(l, game.lastPlayed));
    final size = formatBytes(l, game.sizeBytes);
    return Padding(
      padding: const EdgeInsets.only(top: RdSpace.xs),
      child: NavFocusable(
        id: 'installed:${tile.id}',
        group: group,
        label: tile.name,
        semanticLabel: a11yList(l, [
          tile.name,
          tile.platformName,
          played,
          size,
        ]),
        color: Color(tile.color),
        confirmLabel: l.hintOpen,
        onConfirm: () => GameActions.of(context).openGame(tile),
        onOptions: () => GameActions.of(context).options(tile),
        focusScale: 1.015,
        radius: context.radii.md,
        child: Container(
          padding: const EdgeInsets.symmetric(
            horizontal: RdSpace.sm,
            vertical: RdSpace.xs + 2,
          ),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(context.radii.md),
          ),
          child: Row(
            children: [
              _Cover(tile: tile, size: 40),
              const SizedBox(width: RdSpace.md),
              Expanded(
                child: Text(
                  tile.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.bodyLarge,
                ),
              ),
              const SizedBox(width: RdSpace.md),
              Text(
                '${platformTag(tile.platformSlug)} · $played',
                style: context.text.bodySmall?.copyWith(color: c.textMuted),
              ),
              const SizedBox(width: RdSpace.lg),
              SizedBox(
                width: 76,
                child: Text(
                  size,
                  textAlign: TextAlign.right,
                  style: context.text.labelLarge?.copyWith(
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A library root with its free space (Settings → Library).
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
                context.l10n.downloadsRootUsage(
                  formatBytes(context.l10n, root.usedByGames),
                  formatBytes(context.l10n, root.freeBytes),
                ),
                style: context.text.bodySmall,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
