import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/home/home_controller.dart';
import 'package:rommdeck/theme/tokens.dart';
import 'package:rommdeck/widgets/folder_tile.dart';
import 'package:rommdeck/widgets/game_tile.dart';

import '../fakes/fake_bridge.dart';
import '../helpers.dart';

void main() {
  testWidgets('Select on Home: Edit Home, zoom and Page Mode', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    HomeState home() => container.read(homeControllerProvider);

    await press(tester, LogicalKeyboardKey.keyV);
    expect(nav.activeLayer?.scopeId, 'dialog/quick-menu');
    expect(find.text('Edit Home'), findsWidgets);

    // Zoom keeps the menu open.
    expect(nav.focusId('zoom-in'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.calls, contains('homeSetZoom 5'));
    expect(nav.activeLayer?.scopeId, 'dialog/quick-menu');
    expect(nav.focusId('pages'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.calls, contains('homeSetScrollMode paged'));

    // Edit Home closes it and starts edit mode; Select again offers Done.
    expect(nav.focusId('edit-home'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(nav.activeLayer?.scopeId, 'home');
    expect(home().editing, isTrue);
    await press(tester, LogicalKeyboardKey.keyV);
    expect(find.text('Done editing'), findsWidgets);
    await press(tester, LogicalKeyboardKey.keyV);
    expect(nav.activeLayer?.scopeId, 'home');
  });

  testWidgets('in edit mode A on a game or folder reads the edit action', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    final home = container.read(homeControllerProvider.notifier);

    expect(nav.focusId('home:game/105'), isTrue);
    await settle(tester);
    expect(nav.focusInfo.value.confirmLabel, 'Open');
    home.startEditing();
    await settle(tester);
    expect(nav.focusInfo.value.confirmLabel, 'Move');
    await press(tester, LogicalKeyboardKey.enter);
    expect(container.read(homeControllerProvider).grabbed, 'game/105');
    expect(nav.focusInfo.value.confirmLabel, 'Put down');
    await press(tester, LogicalKeyboardKey.escape);

    expect(nav.focusId('home:platform/2'), isTrue);
    await settle(tester);
    expect(nav.focusInfo.value.confirmLabel, 'Move');
  });

  testWidgets('Home tiles take their corners from the theme token', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    final cell = nav.activeLayer!.nodes['home:game/105']!.rectOf()!.height;
    final element = tester.element(find.byType(GameTileCard).first);
    final expected = element.tokens.layout.tileRadius(cell);
    expect(expected, closeTo(cell * 0.1, 0.01), reason: "the fake's corner");
    for (final card in tester.widgetList<GameTileCard>(
      find.byType(GameTileCard),
    )) {
      expect(card.radius, closeTo(expected, 0.01));
    }
    for (final folder in tester.widgetList<FolderTile>(
      find.byType(FolderTile),
    )) {
      expect(folder.radius, closeTo(expected, 0.01));
    }
  });
}
