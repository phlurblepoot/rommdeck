import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/nav/spatial.dart';

/// A 3×3 grid of 100×100 tiles with 20 px gaps, ids "r,c".
List<NavCandidate> grid({int rows = 3, int cols = 3, String? group}) => [
  for (var r = 0; r < rows; r++)
    for (var c = 0; c < cols; c++)
      NavCandidate(
        '$r,$c',
        Rect.fromLTWH(c * 120.0, r * 120.0, 100, 100),
        group: group,
      ),
];

NavCandidate byId(List<NavCandidate> all, String id) =>
    all.firstWhere((c) => c.id == id);

String? next(
  List<NavCandidate> all,
  String from,
  NavDirection dir, {
  Map<String, NavGroupRules> rules = const {},
  Map<String, String> memory = const {},
}) => findNext(
  from: byId(all, from),
  dir: dir,
  candidates: all,
  rules: rules,
  groupMemory: memory,
);

void main() {
  group('grid moves', () {
    final g = grid();

    test('moves one step in each direction', () {
      expect(next(g, '1,1', NavDirection.up), '0,1');
      expect(next(g, '1,1', NavDirection.down), '2,1');
      expect(next(g, '1,1', NavDirection.left), '1,0');
      expect(next(g, '1,1', NavDirection.right), '1,2');
    });

    test('stops at edges', () {
      expect(next(g, '0,0', NavDirection.up), isNull);
      expect(next(g, '0,0', NavDirection.left), isNull);
      expect(next(g, '2,2', NavDirection.down), isNull);
      expect(next(g, '2,2', NavDirection.right), isNull);
    });

    test('never picks the source itself', () {
      final single = [const NavCandidate('only', Rect.fromLTWH(0, 0, 10, 10))];
      for (final d in NavDirection.values) {
        expect(
          findNext(from: single.first, dir: d, candidates: single),
          isNull,
        );
      }
    });
  });

  group('beam preference', () {
    test('a tile in the beam beats a closer tile outside it (sideways)', () {
      const from = NavCandidate('from', Rect.fromLTWH(0, 0, 100, 100));
      final all = [
        from,
        // Diagonal and near.
        const NavCandidate('diagonal', Rect.fromLTWH(110, 110, 100, 100)),
        // Straight across but farther.
        const NavCandidate('across', Rect.fromLTWH(300, 0, 100, 100)),
      ];
      expect(
        findNext(from: from, dir: NavDirection.right, candidates: all),
        'across',
      );
    });

    test('vertically, a much closer row beats a far tile in the beam', () {
      // Down from the last tile of a full row: the next row is shorter, and a
      // wide tile further down is in the beam. The closer row wins.
      const from = NavCandidate('from', Rect.fromLTWH(240, 0, 100, 100));
      final all = [
        from,
        const NavCandidate('short-row', Rect.fromLTWH(0, 120, 100, 100)),
        const NavCandidate('far-wide', Rect.fromLTWH(0, 500, 400, 100)),
      ];
      expect(
        findNext(from: from, dir: NavDirection.down, candidates: all),
        'short-row',
      );
    });

    test('a big tile to the left picks the in-beam neighbour on the right', () {
      // Home's 2×2 Continue tile beside two rows of small tiles.
      const big = NavCandidate('big', Rect.fromLTWH(0, 0, 240, 240));
      final all = [
        big,
        const NavCandidate('top', Rect.fromLTWH(260, 0, 100, 100)),
        const NavCandidate('bottom', Rect.fromLTWH(260, 140, 100, 100)),
      ];
      expect(
        findNext(from: big, dir: NavDirection.right, candidates: all),
        'top',
      );
      expect(next(all, 'bottom', NavDirection.left), 'big');
      expect(next(all, 'top', NavDirection.left), 'big');
    });

    test('from a wide card, Down picks the small button right below it', () {
      // Settings: a full-width card, a left-aligned button, another card.
      const card = NavCandidate('card', Rect.fromLTWH(0, 0, 1200, 190));
      final all = [
        card,
        const NavCandidate('button', Rect.fromLTWH(0, 204, 140, 44)),
        const NavCandidate('next-card', Rect.fromLTWH(0, 312, 1200, 100)),
      ];
      expect(
        findNext(from: card, dir: NavDirection.down, candidates: all),
        'button',
      );
      expect(next(all, 'button', NavDirection.down), 'next-card');
      expect(next(all, 'next-card', NavDirection.up), 'button');
    });

    test('prefers the nearest by centre when several are in the beam', () {
      const from = NavCandidate('from', Rect.fromLTWH(0, 0, 400, 100));
      final all = [
        from,
        const NavCandidate('a', Rect.fromLTWH(0, 150, 100, 100)),
        const NavCandidate('b', Rect.fromLTWH(150, 150, 100, 100)),
        const NavCandidate('c', Rect.fromLTWH(300, 150, 100, 100)),
      ];
      expect(
        findNext(from: from, dir: NavDirection.down, candidates: all),
        'b',
      );
    });
  });

  group('groups', () {
    test('a row group keeps left and right inside it', () {
      final row = [
        for (var c = 0; c < 3; c++)
          NavCandidate(
            'row$c',
            Rect.fromLTWH(c * 120.0, 0, 100, 100),
            group: 'row',
          ),
        // An unrelated tile directly to the right of the row.
        const NavCandidate('outside', Rect.fromLTWH(360, 0, 100, 100)),
      ];
      const rules = {'row': NavGroupRules.row()};
      expect(next(row, 'row2', NavDirection.right, rules: rules), isNull);
      expect(next(row, 'row2', NavDirection.right), 'outside');
    });

    test('a wrapping row goes back to its first member', () {
      final row = [
        for (var c = 0; c < 4; c++)
          NavCandidate(
            't$c',
            Rect.fromLTWH(c * 120.0, 0, 100, 100),
            group: 'tabs',
          ),
      ];
      const rules = {'tabs': NavGroupRules.row(wrap: true)};
      expect(next(row, 't3', NavDirection.right, rules: rules), 't0');
      expect(next(row, 't0', NavDirection.left, rules: rules), 't3');
      expect(next(row, 't1', NavDirection.right, rules: rules), 't2');
    });

    test('a row group still lets up and down leave', () {
      final all = [
        ...[
          for (var c = 0; c < 3; c++)
            NavCandidate(
              'row$c',
              Rect.fromLTWH(c * 120.0, 0, 100, 100),
              group: 'row',
            ),
        ],
        const NavCandidate('below', Rect.fromLTWH(120, 150, 100, 100)),
      ];
      expect(
        next(
          all,
          'row1',
          NavDirection.down,
          rules: const {'row': NavGroupRules.row()},
        ),
        'below',
      );
    });

    test('entering a group returns to its remembered member', () {
      final all = [
        const NavCandidate('header', Rect.fromLTWH(0, 0, 400, 60)),
        for (var c = 0; c < 3; c++)
          NavCandidate(
            'g$c',
            Rect.fromLTWH(c * 120.0, 100, 100, 100),
            group: 'g',
          ),
      ];
      const rules = {'g': NavGroupRules()};
      // Without memory the nearest member wins.
      expect(next(all, 'header', NavDirection.down, rules: rules), 'g1');
      // With memory, the group's last focus wins.
      expect(
        next(
          all,
          'header',
          NavDirection.down,
          rules: rules,
          memory: const {'g': 'g2'},
        ),
        'g2',
      );
    });

    test('memory is ignored when the remembered member is not in the direction of travel', () {
      final all = [
        const NavCandidate(
          'far-above',
          Rect.fromLTWH(0, -300, 100, 100),
          group: 'g',
        ),
        const NavCandidate('header', Rect.fromLTWH(0, 0, 400, 60)),
        for (var c = 0; c < 3; c++)
          NavCandidate(
            'g$c',
            Rect.fromLTWH(c * 120.0, 100, 100, 100),
            group: 'g',
          ),
      ];
      const rules = {'g': NavGroupRules()};
      expect(
        next(
          all,
          'header',
          NavDirection.down,
          rules: rules,
          memory: const {'g': 'far-above'},
        ),
        'g1',
      );
    });

    test('memory in a farther row of the same group is ignored', () {
      // A toolbar group with a search field on its first row and buttons on
      // its second: Up from the content lands on the nearer row.
      final all = [
        const NavCandidate(
          'search',
          Rect.fromLTWH(800, 0, 300, 48),
          group: 'toolbar',
        ),
        const NavCandidate(
          'grid',
          Rect.fromLTWH(0, 70, 100, 40),
          group: 'toolbar',
        ),
        const NavCandidate(
          'sort',
          Rect.fromLTWH(220, 70, 150, 40),
          group: 'toolbar',
        ),
        const NavCandidate('tile', Rect.fromLTWH(0, 140, 180, 240)),
      ];
      const rules = {'toolbar': NavGroupRules()};
      expect(
        next(
          all,
          'tile',
          NavDirection.up,
          rules: rules,
          memory: const {'toolbar': 'search'},
        ),
        'grid',
      );
      expect(
        next(
          all,
          'tile',
          NavDirection.up,
          rules: rules,
          memory: const {'toolbar': 'sort'},
        ),
        'sort',
      );
    });

    test('memory does not apply to groups that do not remember', () {
      final all = [
        const NavCandidate('header', Rect.fromLTWH(0, 0, 400, 60)),
        for (var c = 0; c < 3; c++)
          NavCandidate(
            'g$c',
            Rect.fromLTWH(c * 120.0, 100, 100, 100),
            group: 'g',
          ),
      ];
      const rules = {'g': NavGroupRules(rememberFocus: false)};
      expect(
        next(
          all,
          'header',
          NavDirection.down,
          rules: rules,
          memory: const {'g': 'g2'},
        ),
        'g1',
      );
    });
  });

  group('geometry helpers', () {
    test('isInDirection', () {
      const a = Rect.fromLTWH(100, 100, 100, 100);
      expect(
        isInDirection(
          a,
          const Rect.fromLTWH(250, 100, 50, 50),
          NavDirection.right,
        ),
        isTrue,
      );
      expect(
        isInDirection(
          a,
          const Rect.fromLTWH(250, 100, 50, 50),
          NavDirection.left,
        ),
        isFalse,
      );
      expect(
        isInDirection(a, const Rect.fromLTWH(100, 0, 50, 50), NavDirection.up),
        isTrue,
      );
      // Overlapping but shifted down counts as down.
      expect(
        isInDirection(
          a,
          const Rect.fromLTWH(100, 150, 100, 100),
          NavDirection.down,
        ),
        isTrue,
      );
    });

    test('weighted distance penalises sideways drift', () {
      const from = Rect.fromLTWH(0, 0, 100, 100);
      const straight = Rect.fromLTWH(200, 0, 100, 100);
      const drift = Rect.fromLTWH(200, 150, 100, 100);
      expect(
        weightedDistance(NavDirection.right, from, straight) <
            weightedDistance(NavDirection.right, from, drift),
        isTrue,
      );
      // Travel counts 13 times more than drift.
      const nearDrift = Rect.fromLTWH(150, 150, 100, 100);
      expect(
        weightedDistance(NavDirection.right, from, nearDrift),
        13 * 50 * 50 + 150 * 150,
      );
    });

    test('firstInReadingOrder picks top-left', () {
      final g = grid();
      expect(firstInReadingOrder(g.reversed)?.id, '0,0');
      expect(firstInReadingOrder(const []), isNull);
    });
  });
}
