import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/home/home_geometry.dart';

import '../fakes/fake_bridge.dart';

HomeLayoutModel _layout({
  int rows = 3,
  int columns = 8,
  int pageColumns = 6,
  HomeScrollMode mode = HomeScrollMode.continuous,
}) {
  final base = FakeBridge().initialHome();
  return HomeLayoutModel(
    sizeClass: base.sizeClass,
    zoom: 4,
    rows: rows,
    scrollMode: mode,
    pageColumns: pageColumns,
    columns: columns,
    edited: false,
    canUndo: false,
    tiles: base.tiles,
  );
}

void main() {
  test('continuous: rows fill the height, columns set the width', () {
    // 3 rows in 500 px: (500 - 2*24 - 2*14) / 3 = 141.33 px cells.
    final g = HomeGeometry.of(_layout(), const Size(1000, 500));
    expect(g.paged, isFalse);
    expect(g.cell, closeTo(141.33, 0.01));
    expect(
      g.rect(0, 0, 2, 2),
      Rect.fromLTWH(24, 24, g.cell * 2 + 14, g.cell * 2 + 14),
    );
    expect(g.rect(3, 1, 1, 1).left, closeTo(24 + 3 * (g.cell + 14), 0.001));
    expect(g.contentWidth, closeTo(24 * 2 + 8 * g.cell + 7 * 14, 0.001));
    // Edit mode makes room for one more column.
    final editing = HomeGeometry.of(
      _layout(),
      const Size(1000, 500),
      editing: true,
    );
    expect(editing.columns, 9);
    // The cell under a tile's top-left corner, rounded to the nearest.
    for (final (offset, cell) in [
      (const Offset(24, 24), (col: 0, row: 0)),
      (Offset(24 + 2.4 * g.step, 24 + 0.6 * g.step), (col: 2, row: 1)),
      (const Offset(-300, -300), (col: 0, row: 0)),
      (Offset(24 + 3 * g.step, 24 + 9 * g.step), (col: 3, row: 2)),
    ]) {
      expect(g.cellAt(offset), cell, reason: '$offset');
    }
  });

  test('Page Mode: a page is the viewport wide, cells centred in it', () {
    // Six columns per page in 1000 px: width bound (1000-48-70)/6 = 147,
    // height bound (600-48-28)/3 = 174.67, so 147 px cells.
    final g = HomeGeometry.of(
      _layout(columns: 8, mode: HomeScrollMode.paged),
      const Size(1000, 600),
    );
    expect(g.paged, isTrue);
    expect(g.cell, closeTo(147, 0.001));
    expect(g.columns, 12, reason: 'whole pages');
    expect(g.pages, 2);
    expect(g.contentWidth, 2000);
    final pageContent = 6 * g.cell + 5 * 14;
    expect(g.inset, closeTo((1000 - pageContent) / 2, 0.001));
    // Column 6 starts page 1.
    expect(g.colLeft(6), closeTo(1000 + g.inset, 0.001));
    expect(g.pageRect(7), const Rect.fromLTWH(1000, 0, 1000, 600));
    // Rows are centred vertically when the width decides the cell size.
    expect(g.top, closeTo((600 - (3 * g.cell + 2 * 14)) / 2, 0.001));
    expect(g.cellAt(Offset(g.colLeft(7), g.top)), (col: 7, row: 0));
    expect(g.cellAt(Offset(g.colLeft(5) + 4, g.top)), (col: 5, row: 0));
  });

  test('tiles are found by point', () {
    final layout = _layout();
    final g = HomeGeometry.of(layout, const Size(1000, 500));
    final cp = g.tileAt(layout.tiles, const Offset(30, 30));
    expect(cp?.id, 'widget/continue_playing');
    final game = g.tileAt(layout.tiles, g.rect(2, 1, 1, 1).center);
    expect(game?.id, 'game/106');
    expect(g.tileAt(layout.tiles, const Offset(5, 5)), isNull);
  });
}
