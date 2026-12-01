import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/game_actions.dart';
import '../widgets/rd_icon_view.dart';
import 'home_controller.dart';
import 'home_tiles.dart';

/// The nav group of the edit bar.
const homeEditGroup = 'home-edit';

String sizeLabel(AppLocalizations l, HomeTileSize s) => switch (s) {
  HomeTileSize.oneByOne => l.homeSize(1, 1),
  HomeTileSize.twoByOne => l.homeSize(2, 1),
  HomeTileSize.twoByTwo => l.homeSize(2, 2),
};

/// Edit mode's controls above the grid: done, add, undo, zoom, Page Mode
/// and reset.
class HomeEditBar extends ConsumerWidget {
  const HomeEditBar({super.key, required this.layout, this.near});

  final HomeLayoutModel layout;

  /// Where an added tile goes: near the focused tile.
  final HomeCell? Function()? near;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final home = ref.read(homeControllerProvider.notifier);
    final paged = layout.scrollMode == HomeScrollMode.paged;
    final c = context.rd;
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.fromLTRB(RdSpace.xl, RdSpace.lg, RdSpace.xl, 0),
      child: Wrap(
        spacing: RdSpace.sm,
        runSpacing: RdSpace.sm,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          RdButton(
            id: 'home-edit:done',
            group: homeEditGroup,
            label: l.homeEditDone,
            icon: RdIcons.check,
            kind: RdButtonKind.primary,
            onPressed: home.stopEditing,
          ),
          RdButton(
            id: 'home-edit:add',
            group: homeEditGroup,
            label: l.homeEditAddTile,
            icon: RdIcons.add,
            onPressed: () => showHomeAddPicker(context, near: near?.call()),
          ),
          RdButton(
            id: 'home-edit:undo',
            group: homeEditGroup,
            label: l.homeEditUndo,
            icon: RdIcons.undo,
            onPressed: layout.canUndo ? home.undo : null,
          ),
          RdButton(
            id: 'home-edit:zoom-out',
            group: homeEditGroup,
            label: l.homeEditMoreRows,
            icon: RdIcons.apps,
            onPressed: layout.zoom > 1
                ? () => home.setZoom(layout.zoom - 1)
                : null,
          ),
          RdButton(
            id: 'home-edit:zoom-in',
            group: homeEditGroup,
            label: l.homeEditFewerRows,
            icon: RdIcons.grid,
            onPressed: layout.zoom < 5
                ? () => home.setZoom(layout.zoom + 1)
                : null,
          ),
          RdButton(
            id: 'home-edit:pages',
            group: homeEditGroup,
            label: paged ? l.homeEditPagesOn : l.homeEditPagesOff,
            icon: RdIcons.layers,
            onPressed: () => home.setScrollMode(
              paged ? HomeScrollMode.continuous : HomeScrollMode.paged,
            ),
          ),
          RdButton(
            id: 'home-edit:reset',
            group: homeEditGroup,
            label: l.homeEditReset,
            icon: RdIcons.refresh,
            onPressed: () async {
              final ok = await confirmDialog(
                context,
                scopeId: 'dialog/home-reset',
                title: l.homeResetTitle,
                message: l.homeResetMessage,
                confirmLabel: l.homeEditReset,
                icon: RdIcons.refresh,
              );
              if (ok) await home.reset();
            },
          ),
          Text(
            l.homeRows(layout.rows),
            style: context.text.bodySmall?.copyWith(color: c.textMuted),
          ),
        ],
      ),
    );
  }
}

typedef _MenuItem = (String id, String label, IconData icon, VoidCallback run);

Future<void> _menu(
  BuildContext context, {
  required String title,
  required List<_MenuItem> items,
}) {
  return showRdDialog<void>(
    context,
    scopeId: 'dialog/home-tile',
    maxWidth: 420,
    builder: (context, close) => RdDialogBody(
      title: title,
      icon: RdIcons.options,
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (i, (id, label, icon, run)) in items.indexed)
            Padding(
              padding: const EdgeInsets.only(bottom: RdSpace.sm),
              child: RdButton(
                id: id,
                label: label,
                icon: icon,
                group: 'menu',
                expand: true,
                autofocus: i == 0,
                onPressed: () {
                  close();
                  run();
                },
              ),
            ),
        ],
      ),
    ),
  );
}

/// X on a tile outside edit mode: a game's options, or Open, with Edit Home
/// and Remove from Home.
Future<void> showHomeTileOptions(
  BuildContext context,
  WidgetRef ref,
  HomeTile tile, {
  VoidCallback? open,
}) {
  final home = ref.read(homeControllerProvider.notifier);
  final l = context.l10n;
  void edit() {
    home.startEditing();
    NavRoot.of(context).focusId(homeNavId(tile.id));
  }

  if (tile.content case HomeTileContent_Game(:final game)) {
    return GameActions.of(context).options(
      game,
      extra: [
        (
          id: 'edit-home',
          label: l.homeEditHome,
          icon: RdIcons.tune,
          onSelected: edit,
        ),
        (
          id: 'remove-tile',
          label: l.homeRemoveTile,
          icon: RdIcons.remove,
          onSelected: () => home.remove(tile.id),
        ),
      ],
    );
  }
  return _menu(
    context,
    title: tileName(l, tile.tile, tile.content),
    items: [
      if (open != null) ('open', l.hintOpen, RdIcons.forward, open),
      ('edit-home', l.homeEditHome, RdIcons.tune, edit),
      (
        'remove-tile',
        l.homeRemoveTile,
        RdIcons.remove,
        () => home.remove(tile.id),
      ),
    ],
  );
}

/// X on a tile in edit mode.
Future<void> showHomeTileEditMenu(
  BuildContext context,
  WidgetRef ref,
  HomeTile tile,
) {
  final home = ref.read(homeControllerProvider.notifier);
  final next = tile.nextSize;
  final l = context.l10n;
  return _menu(
    context,
    title: tileName(l, tile.tile, tile.content),
    items: [
      ('move', l.homeEditMove, RdIcons.move, () => home.grab(tile.id)),
      if (next != null)
        (
          'resize',
          l.homeMakeSize(sizeLabel(l, next)),
          RdIcons.resize,
          () => home.resize(tile),
        ),
      (
        'remove-tile',
        l.homeRemoveTile,
        RdIcons.remove,
        () => home.remove(tile.id),
      ),
      (
        'add-here',
        l.homeAddTileHere,
        RdIcons.add,
        () => showHomeAddPicker(
          context,
          near: HomeCell(col: tile.col, row: tile.row),
        ),
      ),
      ('done', l.homeDoneEditing, RdIcons.check, home.stopEditing),
    ],
  );
}

/// The add picker: widgets, smart folders, platforms, collections and
/// games (searchable). The chosen tile goes to the free spot nearest [near].
Future<void> showHomeAddPicker(BuildContext context, {HomeCell? near}) {
  return showRdDialog<void>(
    context,
    scopeId: 'dialog/home-add',
    maxWidth: 760,
    builder: (context, close) => _AddPicker(near: near, close: close),
  );
}

class _AddPicker extends ConsumerStatefulWidget {
  const _AddPicker({required this.near, required this.close});

  final HomeCell? near;
  final void Function([void]) close;

  @override
  ConsumerState<_AddPicker> createState() => _AddPickerState();
}

class _AddPickerState extends ConsumerState<_AddPicker> {
  final TextEditingController _search = TextEditingController();
  Timer? _debounce;
  late Future<HomeAddOptions> _options = _load();

  Future<HomeAddOptions> _load() {
    final text = _search.text.trim();
    return ref
        .read(bridgeProvider)
        .homeAddOptions(
          ref.read(homeControllerProvider).sizeClass,
          search: text.isEmpty ? null : text,
        );
  }

  @override
  void dispose() {
    _debounce?.cancel();
    _search.dispose();
    super.dispose();
  }

  void _onSearch(String _) {
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 250), () {
      if (mounted) setState(() => _options = _load());
    });
  }

  void _add(HomeAddItem item) {
    widget.close();
    ref.read(homeControllerProvider.notifier).add(item.tile, near: widget.near);
  }

  IconData _icon(HomeAddItem item) => switch (item.tile) {
    HomeTileRef_Widget(:final widget) => widgetIcon(widget),
    HomeTileRef_SmartFolder(:final folder) => smartFolderIcon(folder),
    HomeTileRef_Platform() => RdIcons.gamepad,
    HomeTileRef_Collection() => RdIcons.library,
    HomeTileRef_Game() => RdIcons.gamepad,
  };

  Widget _section(String title, List<HomeAddItem> items) {
    if (items.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: Text(title, style: context.text.titleSmall),
          ),
          const SizedBox(height: RdSpace.sm),
          Wrap(
            spacing: RdSpace.sm,
            runSpacing: RdSpace.sm,
            children: [
              for (final item in items)
                RdButton(
                  id:
                      'add:${switch (item.tile) {
                        HomeTileRef_Game(:final gameId) => 'game/$gameId',
                        HomeTileRef_Platform(:final platformId) => 'platform/$platformId',
                        HomeTileRef_Collection(:final collectionId, :final smart) => 'collection/$smart/$collectionId',
                        HomeTileRef_SmartFolder(:final folder) => 'smart/${folder.name}',
                        HomeTileRef_Widget(:final widget) => 'widget/${widget.name}',
                      }}',
                  label: tileName(context.l10n, item.tile, item.content),
                  icon: item.onHome ? RdIcons.checkCircle : _icon(item),
                  navLabel: item.onHome
                      ? context.l10n.homeOnHome(
                          tileName(context.l10n, item.tile, item.content),
                        )
                      : null,
                  onPressed: item.onHome ? null : () => _add(item),
                ),
            ],
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return RdDialogBody(
      title: l.homeAddTitle,
      icon: RdIcons.add,
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          NavTextField(
            id: 'add:search',
            controller: _search,
            hint: l.homeSearchGames,
            icon: RdIcons.search,
            onChanged: _onSearch,
          ),
          const SizedBox(height: RdSpace.lg),
          FutureBuilder<HomeAddOptions>(
            future: _options,
            builder: (context, snapshot) {
              final o = snapshot.data;
              if (snapshot.hasError) {
                return Text(
                  l.homeErrorListTiles(describeError(snapshot.error!)),
                );
              }
              if (o == null) {
                return const Padding(
                  padding: EdgeInsets.all(RdSpace.xl),
                  child: Center(child: CircularProgressIndicator()),
                );
              }
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _section(l.homeAddGames, o.games),
                  _section(l.homeAddWidgets, o.widgets),
                  _section(l.homeAddSmartFolders, o.smartFolders),
                  _section(l.libraryPlatforms, o.platforms),
                  _section(l.homeAddCollections, o.collections),
                ],
              );
            },
          ),
        ],
      ),
      actions: [
        RdButton(
          id: 'add:cancel',
          label: l.commonCancel,
          onPressed: widget.close,
        ),
      ],
    );
  }
}
