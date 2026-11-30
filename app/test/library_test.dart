import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/pages/games_page.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

void main() {
  testWidgets(
    'games page: first tile focused, Up reaches the toolbar, layouts switch',
    (tester) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      const route = GamesRoute(title: 'Super Nintendo', platformId: 2);
      container.read(shellProvider.notifier).push(route);
      await settle(tester);
      final nav = container.read(navControllerProvider);

      expect(nav.focusedNode?.id, 'game:105');
      final ids = nav.activeLayer!.nodes.keys.toList();
      final rects = {
        for (final id in ids) id: nav.activeLayer!.nodes[id]!.rectOf(),
      };
      await press(tester, LogicalKeyboardKey.arrowUp);
      expect(nav.focusedNode?.id, startsWith('layout:'), reason: '$rects');

      // Choose the list layout.
      await press(tester, LogicalKeyboardKey.arrowRight);
      expect(nav.focusedNode?.id, 'layout:List');
      await press(tester, LogicalKeyboardKey.enter);
      expect(container.read(gamesViewProvider(route)).layout, GamesLayout.list);

      // Down lands in the list; the same game keeps its id across layouts.
      await press(tester, LogicalKeyboardKey.arrowDown);
      expect(nav.focusedNode?.id, startsWith('game:'));
    },
  );
}
