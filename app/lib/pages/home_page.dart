import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../home/home_controller.dart';
import '../home/home_edit.dart';
import '../home/home_grid.dart';
import '../home/home_tiles.dart';
import '../nav/nav_widgets.dart';
import '../shell/quick_menu.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import '../sound/ui_sounds.dart';

/// Home (design 05 §5.2): the editable grid of game, folder and widget
/// tiles. The layout comes from the core per size class; X → Edit Home
/// opens edit mode, where A grabs a tile and the d-pad moves it.
class HomePage extends ConsumerWidget {
  const HomePage({super.key});

  static const _groups = {
    homeGroup: NavGroupRules(),
    homeEditGroup: NavGroupRules.row(),
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(homeControllerProvider);
    final home = ref.read(homeControllerProvider.notifier);
    // The size class follows this screen; the controller only guessed.
    final sizeClass = ref
        .read(bridgeProvider)
        .homeSizeClass(
          homeDeviceKind(),
          MediaQuery.sizeOf(context).shortestSide,
        );
    if (sizeClass != state.sizeClass) {
      WidgetsBinding.instance.addPostFrameCallback(
        (_) => home.setSizeClass(sizeClass),
      );
    }
    // Edit mode's pick-up and put-down sounds (07 §7.2).
    ref.listen(homeControllerProvider.select((s) => s.grabbed), (was, now) {
      if ((was == null) == (now == null)) return;
      ref
          .read(uiSoundsProvider)
          .play(now == null ? UiSound.editPlace : UiSound.editPickup);
    });
    final layout = state.layout;
    return NavScope(
      scopeId: const HomeRoute().scopeId,
      groups: _groups,
      onCommand: (command) => _onCommand(ref, command),
      child: QuickMenuSource(
        title: context.l10n.tabHome,
        builder: (menuContext, menuRef) => _menu(context, menuRef),
        child: layout == null
            ? (state.error != null
                  ? PageError(error: state.error!, onRetry: home.refresh)
                  : const PageLoading())
            : _HomeBody(layout: layout, state: state),
      ),
    );
  }

  /// Select's quick menu: Edit Home, adding a tile, the zoom and Page Mode
  /// (05 §5.2). [context] is Home's own, for what opens after the menu
  /// closes.
  List<QuickMenuSection> _menu(BuildContext context, WidgetRef ref) {
    final state = ref.watch(homeControllerProvider);
    final home = ref.read(homeControllerProvider.notifier);
    final layout = state.layout;
    if (layout == null) return const [];
    final paged = layout.scrollMode == HomeScrollMode.paged;
    final l = context.l10n;
    return [
      QuickMenuSection(l.tabHome, [
        QuickMenuAction(
          id: 'edit-home',
          label: state.editing ? l.homeDoneEditing : l.homeEditHome,
          icon: state.editing ? RdIcons.check : RdIcons.tune,
          onSelected: state.editing ? home.stopEditing : home.startEditing,
        ),
        QuickMenuAction(
          id: 'add-tile',
          label: l.homeAddATile,
          icon: RdIcons.add,
          onSelected: () {
            home.startEditing();
            showHomeAddPicker(context);
          },
        ),
      ]),
      QuickMenuSection(l.homeZoom, [
        QuickMenuAction(
          id: 'zoom-in',
          label: l.homeFewerLargerRows,
          icon: RdIcons.grid,
          keepOpen: true,
          enabled: layout.zoom < 5,
          onSelected: () => home.setZoom(layout.zoom + 1),
        ),
        QuickMenuAction(
          id: 'zoom-out',
          label: l.homeMoreSmallerRows,
          icon: RdIcons.apps,
          keepOpen: true,
          enabled: layout.zoom > 1,
          onSelected: () => home.setZoom(layout.zoom - 1),
        ),
        QuickMenuToggle(
          id: 'pages',
          label: l.homePageMode,
          icon: RdIcons.layers,
          value: paged,
          onChanged: (on) => home.setScrollMode(
            on ? HomeScrollMode.paged : HomeScrollMode.continuous,
          ),
        ),
      ]),
    ];
  }

  /// Edit mode's controller keys: the d-pad moves a grabbed tile, B drops
  /// it, and B again leaves edit mode.
  bool _onCommand(WidgetRef ref, NavCommand command) {
    final state = ref.read(homeControllerProvider);
    final home = ref.read(homeControllerProvider.notifier);
    if (state.grabbed != null) {
      final direction = switch (command) {
        NavCommand.left => HomeDirection.left,
        NavCommand.right => HomeDirection.right,
        NavCommand.up => HomeDirection.up,
        NavCommand.down => HomeDirection.down,
        _ => null,
      };
      if (direction != null) {
        home.nudgeGrabbed(direction);
        return true;
      }
      if (command == NavCommand.back) {
        home.drop();
        return true;
      }
    }
    if (state.editing && command == NavCommand.back) {
      home.stopEditing();
      return true;
    }
    return false;
  }
}

class _HomeBody extends ConsumerWidget {
  const _HomeBody({required this.layout, required this.state});

  final HomeLayoutModel layout;
  final HomeState state;

  /// What A does on a tile outside edit mode.
  VoidCallback? _open(BuildContext context, WidgetRef ref, HomeTile tile) {
    final actions = GameActions.of(context);
    final shell = ref.read(shellProvider.notifier);
    final c = context.rd;
    return switch (tile.content) {
      HomeTileContent_Game(:final game) => () => actions.openGame(game),
      HomeTileContent_Folder(:final folder) => () => shell.push(
        GamesRoute.forQuery(
          folder.query,
          title: tileName(context.l10n, tile.tile, tile.content),
          color: folderColor(c, tile.tile, folder),
        ),
      ),
      HomeTileContent_Widget(:final widget) => switch (widget) {
        HomeWidget_ContinuePlaying(:final game?) => () => actions.play(game),
        HomeWidget_ContinuePlaying() => () => shell.selectTab(ShellTab.library),
        HomeWidget_RecentlyPlayed(:final query) => () => shell.push(
          GamesRoute.forQuery(
            query,
            title: widgetName(context.l10n, HomeWidgetKind.recentlyPlayed),
          ),
        ),
        HomeWidget_Downloads() => () => shell.selectTab(ShellTab.downloads),
        HomeWidget_SyncStatus(:final conflicts) when conflicts > 0 => () async {
          final open = await ref.read(bridgeProvider).pendingConflicts();
          if (open.isNotEmpty) await actions.resolve(open.first);
        },
        HomeWidget_SyncStatus() || HomeWidget_Clock() => null,
        HomeWidget_RommStats() => () => shell.selectTab(ShellTab.library),
      },
    };
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final home = ref.read(homeControllerProvider.notifier);
    final nav = NavRoot.of(context);

    /// The tile focused last (the edit bar has focus while it is used).
    HomeTile? focused() {
      final id = nav.activeLayer?.groupMemory[homeGroup];
      return layout.tiles
          .where((t) => id != null && homeNavId(t.id) == id)
          .firstOrNull;
    }

    final editing = state.editing;
    final Widget grid = layout.tiles.isEmpty && !editing
        ? Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                EmptyState(icon: RdIcons.tune, title: context.l10n.homeEmpty),
                const SizedBox(height: RdSpace.lg),
                RdButton(
                  id: 'home:add-first',
                  label: context.l10n.homeAddTiles,
                  icon: RdIcons.add,
                  kind: RdButtonKind.primary,
                  autofocus: true,
                  onPressed: () {
                    home.startEditing();
                    showHomeAddPicker(context);
                  },
                ),
              ],
            ),
          )
        : HomeGrid(
            layout: layout,
            editing: editing,
            grabbed: state.grabbed,
            onOpen: (tile) => editing
                ? () => state.grabbed == tile.id
                      ? home.drop()
                      : home.grab(tile.id)
                : _open(context, ref, tile),
            onOptions: (tile) => editing
                ? showHomeTileEditMenu(context, ref, tile)
                : showHomeTileOptions(
                    context,
                    ref,
                    tile,
                    open: _open(context, ref, tile),
                  ),
            onDragTo: (tile, col, row, continues) =>
                home.moveTo(tile.id, col, row, continues: continues),
          );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (layout.syncProgress != null)
          Padding(
            padding: const EdgeInsets.fromLTRB(
              RdSpace.xl,
              RdSpace.lg,
              RdSpace.xl,
              0,
            ),
            child: _SyncBanner(progress: layout.syncProgress!),
          ),
        if (editing)
          HomeEditBar(
            layout: layout,
            near: () {
              final t = focused();
              return t == null ? null : HomeCell(col: t.col, row: t.row);
            },
          ),
        Expanded(child: grid),
      ],
    );
  }
}

class _SyncBanner extends StatelessWidget {
  const _SyncBanner({required this.progress});

  final SyncProgress progress;

  @override
  Widget build(BuildContext context) {
    final fraction = progress.total == 0 ? 0.0 : progress.done / progress.total;
    return MergeSemantics(
      child: Row(
        children: [
          RdIconView(RdIcons.sync, size: 20, color: context.rd.accentColor),
          const SizedBox(width: RdSpace.sm),
          Text(progress.label, style: context.text.titleSmall),
          const SizedBox(width: RdSpace.md),
          Expanded(child: ProgressBar(value: fraction, height: 6)),
          const SizedBox(width: RdSpace.md),
          Text(
            context.l10n.homeSyncProgress(progress.done, progress.total),
            style: context.text.bodySmall,
          ),
        ],
      ),
    );
  }
}
