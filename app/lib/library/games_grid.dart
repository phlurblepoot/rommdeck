import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../theme/tokens.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import 'library_view.dart';
import 'library_widgets.dart';

/// The grid layout (05 §5.3, iiSU and Cocoon): uniform covers, as many
/// columns as the zoom level allows. Only the rows on screen (and half a
/// screen either side) are built, and their pages of games are fetched as
/// they come near, so a 30,000-game library scrolls like a short one.
class GamesGrid extends ConsumerStatefulWidget {
  const GamesGrid({
    super.key,
    required this.query,
    required this.total,
    required this.zoom,
    required this.focused,
    required this.storageId,
    this.autofocus = true,
    this.jumpSlot,
  });

  /// Where the page looks for the layout on screen (L3/R3).
  final JumpSlot? jumpSlot;

  /// Where the scroll offset is kept, so coming back lands where it was.
  final String storageId;
  final LibraryQuery query;
  final int total;

  /// 1–5: larger covers and fewer columns as it grows.
  final int zoom;

  /// The focused game, for the backdrop.
  final ValueNotifier<GameTile?> focused;
  final bool autofocus;

  @override
  ConsumerState<GamesGrid> createState() => _GamesGridState();
}

/// The grid's geometry for a width: columns, tile size and row pitch.
@immutable
class GridGeometry {
  const GridGeometry._(this.columns, this.tileWidth, this.gap, this.padding);

  factory GridGeometry.forWidth(double width, int zoom) {
    const padding = RdSpace.xl;
    const gap = RdSpace.lg + 4;
    final inner = math.max(0.0, width - padding * 2);
    final columns = math.max(
      2,
      ((inner + gap) / (gridTileWidth(zoom) + gap)).floor(),
    );
    final tile = (inner - gap * (columns - 1)) / columns;
    return GridGeometry._(columns, tile, gap, padding);
  }

  final int columns;
  final double tileWidth;
  final double gap;
  final double padding;

  /// Covers are 3:4.
  static const aspect = 0.75;
  double get tileHeight => tileWidth / aspect;
  double get rowPitch => tileHeight + gap;

  /// The scroll offset that puts [index]'s row a little below the top.
  double offsetOf(int index) => math.max(0, (index ~/ columns) * rowPitch);
}

class _GamesGridState extends ConsumerState<GamesGrid>
    implements LibraryJumpTarget {
  final ScrollController _scroll = ScrollController();
  GridGeometry? _geometry;
  int _focusedIndex = 0;

  @override
  void initState() {
    super.initState();
    widget.jumpSlot?.claim(this);
  }

  @override
  void dispose() {
    widget.jumpSlot?.release(this);
    _scroll.dispose();
    super.dispose();
  }

  @override
  (LibraryQuery, int)? get jumpFrom => (widget.query, _focusedIndex);

  @override
  void jumpTo(int index) {
    final g = _geometry;
    if (g == null) return;
    // Later jumps start from here even before the tile has focus.
    _focusedIndex = index;
    scrollToOffset(context, _scroll, g.offsetOf(index));
    final pager = pagerOf(ref, widget.query);
    focusIndexWhenBuilt(
      context: context,
      index: index,
      navIdAt: (i) {
        final t = pager.itemAt(i);
        return t == null ? null : 'game:${t.id}';
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    ref.watch(libraryPagerProvider(widget.query));
    final pager = pagerOf(ref, widget.query);
    final actions = GameActions.of(context);
    final total = widget.total;
    return LayoutBuilder(
      builder: (context, constraints) {
        final g = GridGeometry.forWidth(constraints.maxWidth, widget.zoom);
        _geometry = g;
        return GridView.builder(
          key: PageStorageKey('${widget.storageId}/grid'),
          controller: _scroll,
          // Room above the first row for a focused cover's growth and ring.
          padding: EdgeInsets.fromLTRB(
            g.padding,
            RdSpace.xl,
            g.padding,
            RdSpace.xl,
          ),
          scrollCacheExtent: const ScrollCacheExtent.viewport(0.5),
          gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
            crossAxisCount: g.columns,
            mainAxisSpacing: g.gap,
            crossAxisSpacing: g.gap,
            childAspectRatio: GridGeometry.aspect,
          ),
          itemCount: total,
          itemBuilder: (context, i) {
            // Fetch the next page before it scrolls into view.
            pager.ensureIndex(math.min(total - 1, i + kLibraryPageSize ~/ 2));
            final tile = pager.itemAt(i);
            if (tile == null) return const SkeletonTile();
            return GameTileCard(
              key: ValueKey(tile.id),
              tile: tile,
              navId: 'game:${tile.id}',
              autofocus: i == 0 && widget.autofocus,
              onOpen: () => actions.openGame(tile),
              onOptions: () => actions.options(tile),
              onFocusChange: (on) {
                if (!on) return;
                _focusedIndex = i;
                widget.focused.value = tile;
              },
            );
          },
        );
      },
    );
  }
}
