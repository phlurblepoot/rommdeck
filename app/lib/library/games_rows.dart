import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/page_states.dart';
import '../widgets/section.dart';
import 'library_view.dart';
import 'library_widgets.dart';

/// The nav group of one row.
String rowGroup(LibraryRowKind kind) => 'row:${rowId(kind)}';

/// The nav id of a game in a row (a game can be in several rows).
String rowGameId(LibraryRowKind kind, int gameId) =>
    'row:${rowId(kind)}:game:$gameId';

/// The rows layout (05 §5.3, Argosy): horizontal rows of covers (Continue
/// playing, Installed, a row per genre, Recently added, then everything),
/// with the focused game's art behind. Rows and the covers in them are
/// built as they come into view, and each row pages its games on its own.
class GamesRows extends ConsumerStatefulWidget {
  const GamesRows({
    super.key,
    required this.query,
    required this.focused,
    required this.storageId,
    this.autofocus = true,
    this.jumpSlot,
  });

  /// Where the page looks for the layout on screen (L3/R3).
  final JumpSlot? jumpSlot;

  /// The page's games; the core picks the rows from them.
  final LibraryQuery query;
  final ValueNotifier<GameTile?> focused;
  final String storageId;
  final bool autofocus;

  /// The nav groups of [rows] (left and right stay in a row).
  static Map<String, NavGroupRules> groupsFor(List<LibraryRow> rows) => {
    for (final r in rows) rowGroup(r.kind): const NavGroupRules.row(),
  };

  @override
  ConsumerState<GamesRows> createState() => _GamesRowsState();
}

class _GamesRowsState extends ConsumerState<GamesRows>
    implements LibraryJumpTarget {
  /// The focused row and the position in it.
  LibraryRow? _row;
  int _index = 0;
  final Map<String, ScrollController> _controllers = {};
  double _pitch = 1;

  @override
  void initState() {
    super.initState();
    widget.jumpSlot?.claim(this);
  }

  @override
  void dispose() {
    widget.jumpSlot?.release(this);
    for (final c in _controllers.values) {
      c.dispose();
    }
    super.dispose();
  }

  ScrollController _controllerFor(LibraryRow row) =>
      _controllers.putIfAbsent(rowId(row.kind), ScrollController.new);

  // Letter jumps move along the focused row.
  @override
  (LibraryQuery, int)? get jumpFrom {
    final row = _row;
    return row == null ? null : (row.query, _index);
  }

  @override
  void jumpTo(int index) {
    final row = _row;
    if (row == null) return;
    // Later jumps start from here even before the cover has focus.
    _index = index;
    final controller = _controllerFor(row);
    scrollToOffset(context, controller, index * _pitch);
    final pager = pagerOf(ref, row.query);
    focusIndexWhenBuilt(
      context: context,
      index: index,
      navIdAt: (i) {
        final t = pager.itemAt(i);
        return t == null ? null : rowGameId(row.kind, t.id);
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final rows = ref.watch(libraryRowsProvider(widget.query));
    return rows.when(
      skipLoadingOnRefresh: true,
      skipLoadingOnReload: true,
      loading: () => const PageLoading(),
      error: (e, _) => PageError(
        error: e,
        onRetry: () => ref.invalidate(libraryRowsProvider(widget.query)),
      ),
      data: (rows) => LayoutBuilder(
        builder: (context, constraints) {
          // About two and a half rows on screen.
          final coverH = math.max(
            110.0,
            math.min(260.0, constraints.maxHeight / 2.6 - 56),
          );
          final coverW = coverH * 0.75;
          const gap = RdSpace.lg;
          _pitch = coverW + gap;
          return ListView.builder(
            key: PageStorageKey('${widget.storageId}/rows'),
            padding: const EdgeInsets.only(top: RdSpace.sm, bottom: RdSpace.xl),
            scrollCacheExtent: const ScrollCacheExtent.viewport(0.5),
            itemCount: rows.length,
            itemBuilder: (context, r) => _Row(
              key: ValueKey(rowId(rows[r].kind)),
              row: rows[r],
              coverWidth: coverW,
              coverHeight: coverH,
              gap: gap,
              controller: _controllerFor(rows[r]),
              storageId: widget.storageId,
              autofocus: r == 0 && widget.autofocus,
              onFocus: (index, tile) {
                _row = rows[r];
                _index = index;
                widget.focused.value = tile;
              },
            ),
          );
        },
      ),
    );
  }
}

class _Row extends ConsumerWidget {
  const _Row({
    super.key,
    required this.row,
    required this.coverWidth,
    required this.coverHeight,
    required this.gap,
    required this.controller,
    required this.storageId,
    required this.onFocus,
    this.autofocus = false,
  });

  final LibraryRow row;
  final double coverWidth;
  final double coverHeight;
  final double gap;
  final ScrollController controller;
  final String storageId;
  final void Function(int index, GameTile tile) onFocus;
  final bool autofocus;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.watch(libraryPagerProvider(row.query));
    final pager = pagerOf(ref, row.query);
    final actions = GameActions.of(context);
    final total = row.total;
    return Padding(
      padding: const EdgeInsets.only(top: RdSpace.md),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SectionHeader(
            rowTitle(context.l10n, row.kind),
            trailing: '$total',
            padding: const EdgeInsets.fromLTRB(
              RdSpace.xl,
              0,
              RdSpace.xl,
              RdSpace.sm,
            ),
          ),
          SizedBox(
            height: coverHeight + RdSpace.md * 2,
            child: ListView.builder(
              key: PageStorageKey('$storageId/row/${rowId(row.kind)}'),
              controller: controller,
              scrollDirection: Axis.horizontal,
              padding: EdgeInsets.symmetric(
                horizontal: RdSpace.xl,
                vertical: RdSpace.md,
              ),
              itemExtent: coverWidth + gap,
              scrollCacheExtent: const ScrollCacheExtent.viewport(0.5),
              itemCount: total,
              itemBuilder: (context, i) {
                pager.ensureIndex(
                  math.min(total - 1, i + kLibraryPageSize ~/ 2),
                );
                final tile = pager.itemAt(i);
                return Padding(
                  padding: EdgeInsets.only(right: gap),
                  child: tile == null
                      ? const SkeletonTile()
                      : GameTileCard(
                          key: ValueKey(tile.id),
                          tile: tile,
                          navId: rowGameId(row.kind, tile.id),
                          group: rowGroup(row.kind),
                          autofocus: autofocus && i == 0,
                          onOpen: () => actions.openGame(tile),
                          onOptions: () => actions.options(tile),
                          onFocusChange: (on) {
                            if (on) onFocus(i, tile);
                          },
                        ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
