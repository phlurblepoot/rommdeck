import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/keyboard/keyboard_layout.dart';
import 'package:rommdeck/nav/spatial.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// A controller button, as the Rust input hub delivers it.
Future<void> pad(WidgetTester tester, FakeBridge bridge, NavAction a) async {
  bridge.emit(AppEvent.nav(action: a));
  await settle(tester, const Duration(milliseconds: 300));
}

/// Types [text] on the on-screen keyboard's letters page with the d-pad
/// and A, starting at [from]; returns where focus ends. The keyboard's own
/// grid model tracks focus, so rows of different widths are followed
/// exactly.
Future<OskPos> typeWithPad(
  WidgetTester tester,
  FakeBridge bridge,
  String text, {
  required OskPos from,
  int suggestions = 0,
  OskVariant variant = OskVariant.text,
}) async {
  final rows = OskLayout.rows(OskPage.letters, variant: variant);
  final grid = OskGrid.of(rows, suggestions: suggestions);
  final offset = suggestions > 0 ? 1 : 0;
  var at = from;
  for (final ch in text.split('')) {
    OskPos? target;
    for (var r = 0; r < rows.length && target == null; r++) {
      final c = rows[r].indexWhere(
        (k) => k.kind == OskKeyKind.char && k.lower == ch,
      );
      if (c >= 0) target = OskPos(r + offset, c);
    }
    if (target == null) throw ArgumentError('no key for "$ch"');
    while (at.row != target.row) {
      final dir = target.row > at.row ? NavDirection.down : NavDirection.up;
      await pad(
        tester,
        bridge,
        dir == NavDirection.down ? NavAction.down : NavAction.up,
      );
      at = grid.move(at, dir);
    }
    while (at.col != target.col) {
      final dir = target.col > at.col ? NavDirection.right : NavDirection.left;
      await pad(
        tester,
        bridge,
        dir == NavDirection.right ? NavAction.right : NavAction.left,
      );
      at = grid.move(at, dir);
    }
    await pad(tester, bridge, NavAction.confirm);
  }
  return at;
}
