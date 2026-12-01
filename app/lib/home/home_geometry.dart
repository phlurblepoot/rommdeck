import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../core/bridge.dart';

/// Where Home's cells are on screen, for a layout drawn in a viewport.
/// Drawing math only: which cell a tile is in is the core's.
///
/// - Continuously scrolling, the rows fill the height and the content is as
///   wide as the columns.
/// - In Page Mode a page is exactly as wide as the viewport (so a page
///   scroll lands on a page), and its cells are centred in it, square, as
///   large as both the rows and the page's columns allow.
@immutable
class HomeGeometry {
  const HomeGeometry._({
    required this.viewport,
    required this.rows,
    required this.columns,
    required this.pageColumns,
    required this.paged,
    required this.cell,
    required this.gap,
    required this.pad,
    required this.top,
    required this.inset,
  });

  factory HomeGeometry.of(
    HomeLayoutModel layout,
    Size viewport, {
    bool editing = false,
    double gap = 14,
    double pad = 24,
  }) {
    final rows = math.max(1, layout.rows);
    final paged = layout.scrollMode == HomeScrollMode.paged;
    final pageColumns = math.max(1, layout.pageColumns);
    final fromHeight = (viewport.height - pad * 2 - gap * (rows - 1)) / rows;
    final fromWidth =
        (viewport.width - pad * 2 - gap * (pageColumns - 1)) / pageColumns;
    final cell = math.max(
      40.0,
      paged ? math.min(fromHeight, fromWidth) : fromHeight,
    );
    final gridHeight = rows * cell + (rows - 1) * gap;
    // Edit mode shows room for one more column (one more page) to move to.
    final extra = editing ? (paged ? pageColumns : 1) : 0;
    var columns = layout.columns + extra;
    if (paged) {
      columns = math.max(
        pageColumns,
        (columns / pageColumns).ceil() * pageColumns,
      );
    }
    return HomeGeometry._(
      viewport: viewport,
      rows: rows,
      columns: math.max(1, columns),
      pageColumns: pageColumns,
      paged: paged,
      cell: cell,
      gap: gap,
      pad: pad,
      top: paged ? math.max(pad, (viewport.height - gridHeight) / 2) : pad,
      inset: paged
          ? (viewport.width - (pageColumns * cell + (pageColumns - 1) * gap)) /
                2
          : pad,
    );
  }

  final Size viewport;
  final int rows;

  /// Columns drawn (whole pages in Page Mode).
  final int columns;
  final int pageColumns;
  final bool paged;
  final double cell;
  final double gap;
  final double pad;

  /// Where row 0 starts.
  final double top;

  /// Where column 0 of each page starts, from the page's left edge.
  final double inset;

  double get step => cell + gap;

  int get pages => paged ? columns ~/ pageColumns : 1;

  /// The width of the scrolling content.
  double get contentWidth => paged
      ? pages * viewport.width
      : pad * 2 + columns * cell + (columns - 1) * gap;

  /// The left edge of a column's cell.
  double colLeft(int col) {
    if (!paged) return pad + col * step;
    final page = col ~/ pageColumns;
    return page * viewport.width + inset + (col - page * pageColumns) * step;
  }

  /// A tile's rectangle in content coordinates.
  Rect rect(int col, int row, int width, int height) => Rect.fromLTWH(
    colLeft(col),
    top + row * step,
    width * cell + (width - 1) * gap,
    height * cell + (height - 1) * gap,
  );

  Rect tileRect(HomeTile t) => rect(t.col, t.row, t.width, t.height);

  /// In Page Mode, the page holding a column (in content coordinates).
  Rect pageRect(int col) => Rect.fromLTWH(
    (col ~/ pageColumns) * viewport.width,
    0,
    viewport.width,
    viewport.height,
  );

  /// The cell nearest to a tile whose top-left corner is at [topLeft].
  ({int col, int row}) cellAt(Offset topLeft) {
    final row = ((topLeft.dy - top) / step).round().clamp(0, rows - 1);
    if (!paged) {
      return (col: math.max(0, ((topLeft.dx - pad) / step).round()), row: row);
    }
    final page = math.max(
      0,
      ((topLeft.dx + cell / 2) / viewport.width).floor(),
    );
    final within = ((topLeft.dx - page * viewport.width - inset) / step)
        .round()
        .clamp(0, pageColumns - 1);
    return (col: page * pageColumns + within, row: row);
  }

  /// The tile at a point in content coordinates.
  HomeTile? tileAt(Iterable<HomeTile> tiles, Offset point) {
    for (final t in tiles) {
      if (tileRect(t).contains(point)) return t;
    }
    return null;
  }
}
