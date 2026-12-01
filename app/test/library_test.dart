import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/library/library_view.dart';
import 'package:rommdeck/nav/nav_controller.dart';
import 'package:rommdeck/widgets/game_tile.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

const _snes = GamesRoute(title: 'Super Nintendo', platformId: 2);

/// Opens [route] in the Library tab.
Future<void> _open(
  WidgetTester tester,
  dynamic container,
  ShellRoute route,
) async {
  container.read(shellProvider.notifier).selectTab(ShellTab.library);
  await settle(tester);
  if (route is! PlatformsRoute) {
    container.read(shellProvider.notifier).push(route);
    await settle(tester);
  }
}

/// Picks an option in the open quick menu by its nav id.
Future<void> _choose(WidgetTester tester, NavController nav, String id) async {
  expect(nav.focusId(id), isTrue, reason: '$id is in the quick menu');
  await press(tester, LogicalKeyboardKey.enter);
}

Future<void> _layout(
  WidgetTester tester,
  NavController nav,
  String layout,
) async {
  await press(tester, LogicalKeyboardKey.keyV);
  expect(nav.activeLayer?.scopeId, 'dialog/quick-menu');
  await _choose(tester, nav, 'layout:GamesLayout.$layout');
  await press(tester, LogicalKeyboardKey.keyV);
  expect(nav.activeLayer?.scopeId, isNot('dialog/quick-menu'));
}

void main() {
  testWidgets('games grid: first game focused, Up reaches Sort & view', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, _snes);
    final nav = container.read(navControllerProvider);

    expect(find.byType(GameTileCard), findsNWidgets(3));
    // Name order: Crystal Courier, Harbor Lights, Sky Garden.
    expect(nav.focusedNode?.id, 'game:107');
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 'game:105');
    await press(tester, LogicalKeyboardKey.arrowUp);
    expect(nav.focusedNode?.id, 'sort-view');
    // The header button opens the same quick menu as Select (touch, mouse).
    await press(tester, LogicalKeyboardKey.enter);
    expect(nav.activeLayer?.scopeId, 'dialog/quick-menu');
    await press(tester, LogicalKeyboardKey.escape);
    expect(nav.activeLayer?.scopeId, _snes.scopeId);
  });

  testWidgets('quick menu: sort, order and filters change the list', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, _snes);
    final nav = container.read(navControllerProvider);

    await press(tester, LogicalKeyboardKey.keyV);
    expect(find.text('Sort by'), findsNothing, reason: 'sections, not labels');
    expect(find.text('Name'), findsWidgets);
    expect(find.text('A to Z'), findsOneWidget);
    expect(find.text('Installed only'), findsOneWidget);

    // Z to A: the list turns round, the menu stays open.
    await _choose(tester, nav, 'order:true');
    expect(nav.activeLayer?.scopeId, 'dialog/quick-menu');
    expect(container.read(gamesViewProvider(_snes)).reverse, isTrue);
    // A new sort field starts in its usual direction.
    await _choose(tester, nav, 'sort:LibrarySort.lastPlayed');
    final view = container.read(gamesViewProvider(_snes));
    expect((view.sort, view.reverse), (LibrarySort.lastPlayed, false));
    expect(find.text('Most recent first'), findsOneWidget);

    await _choose(tester, nav, 'filter:favorites');
    expect(container.read(gamesViewProvider(_snes)).favoritesOnly, isTrue);
    await press(tester, LogicalKeyboardKey.keyV);
    expect(find.byType(GameTileCard), findsOneWidget);
    expect(find.textContaining('favourites only'), findsOneWidget);
  });

  testWidgets('layouts switch from the quick menu and are remembered', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, _snes);
    final nav = container.read(navControllerProvider);

    await _layout(tester, nav, 'list');
    expect(
      bridge.appearanceCalls,
      contains('setPageLayout games/platform/2 list'),
    );
    // The choice is also the default of pages without one.
    expect(bridge.appearanceCalls, contains('setPageLayout games list'));
    expect(nav.focusedNode?.id, startsWith('game:'));
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, startsWith('game:'));

    // Another platform without a choice of its own follows it.
    container.read(shellProvider.notifier).pop();
    await settle(tester);
    container
        .read(shellProvider.notifier)
        .push(const GamesRoute(title: 'NES', platformId: 1));
    await settle(tester);
    expect(
      bridge.appearanceNow.prefs.pageLayouts.map(
        (l) => '${l.page}=${l.layout}',
      ),
      containsAll(['games/platform/2=list', 'games=list']),
    );
    expect(find.text('Pixel Racer'), findsWidgets);
  });

  testWidgets('list layout: the details pane follows focus', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, _snes);
    final nav = container.read(navControllerProvider);
    await _layout(tester, nav, 'list');

    expect(nav.focusedNode?.id, 'game:107');
    await settle(tester);
    expect(bridge.calls, contains('gameSummary 107'));
    expect(find.text('About Crystal Courier.'), findsOneWidget);
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, 'game:105');
    await settle(tester);
    expect(find.text('About Harbor Lights.'), findsOneWidget);
    expect(find.text('Save conflict'), findsWidgets);
    expect(find.text('Played 1 h 15 min'), findsOneWidget);
  });

  testWidgets('carousel: left and right move, LB/RB jump platforms', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, _snes);
    final nav = container.read(navControllerProvider);
    await _layout(tester, nav, 'carousel');

    expect(nav.focusedNode?.id, 'game:107');
    // Platform pills along the top.
    expect(nav.activeLayer!.nodes.keys, containsAll(['pill:1', 'pill:2']));
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 'game:105');
    await press(tester, LogicalKeyboardKey.arrowLeft);
    expect(nav.focusedNode?.id, 'game:107');

    // RB: the next platform takes this page's place (NES wraps around).
    await press(tester, LogicalKeyboardKey.keyE);
    final shell = container.read(shellProvider);
    expect(shell.tab, ShellTab.library);
    expect(shell.current, isA<GamesRoute>());
    expect((shell.current as GamesRoute).platformId, 1);
    expect(shell.stacks[ShellTab.library]!.length, 2);
    expect(nav.focusedNode?.id, 'game:100');
    // Back still returns to the Library.
    await press(tester, LogicalKeyboardKey.escape);
    expect(container.read(shellProvider).current, isA<PlatformsRoute>());
  });

  testWidgets('rows: a row per kind, left and right stay in a row', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, _snes);
    final nav = container.read(navControllerProvider);
    await _layout(tester, nav, 'rows');

    expect(find.text('Continue playing'), findsOneWidget);
    expect(find.text('Installed'), findsWidgets);
    expect(find.text('All games'), findsOneWidget);
    // Focus stays near where it was on screen: the first row.
    expect(nav.focusedNode?.id, startsWith('row:continue:'));
    // Continue playing: Harbor Lights, Sky Garden.
    expect(nav.focusId('row:continue:game:105'), isTrue);
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 'row:continue:game:106');
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(
      nav.focusedNode?.id,
      'row:continue:game:106',
      reason: 'the end of a row',
    );
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, startsWith('row:installed:'));
  });

  testWidgets('L3/R3 jump by letter in a 30,000-game list, building little', (
    tester,
  ) async {
    final bridge = FakeBridge()..syntheticTotal = 30000;
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, const GamesRoute(title: 'All games'));
    final nav = container.read(navControllerProvider);

    expect(nav.focusedNode?.id, 'game:1000000');
    final built = find.byType(GameTileCard).evaluate().length;
    expect(built, lessThan(120), reason: 'only what shows is built: $built');
    final pagesBefore = bridge.calls
        .where((c) => c.startsWith('libraryPage'))
        .length;
    expect(pagesBefore, lessThan(6));

    // R3 ("]"): the first game under B, about 1,154 games down, with the
    // letter shown large for a moment.
    await tester.sendKeyEvent(LogicalKeyboardKey.bracketRight);
    await tester.pump(const Duration(milliseconds: 100));
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('B'), findsOneWidget, reason: 'the letter shows large');
    await settle(tester);
    final b = (30000 / 26).ceil();
    expect(nav.focusedNode?.id, 'game:${1000000 + b}');
    expect(find.byType(GameTileCard).evaluate().length, lessThan(120));

    // Many jumps on: still a handful of pages fetched, never the list.
    for (var i = 0; i < 24; i++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.bracketRight);
      await tester.pump(const Duration(milliseconds: 50));
    }
    await settle(tester);
    expect(nav.focusedNode?.label, startsWith('Z game'));
    expect(find.byType(GameTileCard).evaluate().length, lessThan(120));
    final pages = bridge.calls.where((c) => c.startsWith('libraryPage')).length;
    expect(pages, lessThan(120), reason: '$pages pages of 48 fetched');
    expect(bridge.calls.where((c) => c == 'libraryJumpIndex').length, 1);

    // L3 ("["): back a letter.
    await press(tester, LogicalKeyboardKey.bracketLeft);
    await settle(tester);
    expect(nav.focusedNode?.label, startsWith('Y game'));
  });

  testWidgets('platforms page: folders and collections, then platforms', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, const PlatformsRoute());
    final nav = container.read(navControllerProvider);

    expect(find.text('All games'), findsWidgets);
    expect(find.text('Couch co-op'), findsOneWidget);
    expect(find.text('Unfinished'), findsOneWidget);
    expect(nav.focusedNode?.id, 'folder:all');
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, startsWith('platform:'));

    // A collection opens its games.
    expect(nav.focusId('collection:1'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    final route = container.read(shellProvider).current as GamesRoute;
    expect((route.title, route.collectionId), ('Couch co-op', 1));
    expect(find.text('Pixel Racer'), findsWidgets);
    expect(find.text('Sky Garden'), findsWidgets);
    expect(find.text('Harbor Lights'), findsNothing);
  });

  testWidgets('platforms page: showcase and XMB list layouts', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    await _open(tester, container, const PlatformsRoute());
    final nav = container.read(navControllerProvider);

    await press(tester, LogicalKeyboardKey.keyV);
    await _choose(tester, nav, 'layout:PlatformsLayout.showcase');
    await press(tester, LogicalKeyboardKey.keyV);
    expect(
      bridge.appearanceCalls,
      contains('setPageLayout platforms showcase'),
    );
    expect(nav.activeLayer!.nodes.keys, contains('platform:1'));
    expect(nav.focusId('platform:1'), isTrue);
    await settle(tester);
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 'platform:2');

    await press(tester, LogicalKeyboardKey.keyV);
    await _choose(tester, nav, 'layout:PlatformsLayout.xmb');
    await press(tester, LogicalKeyboardKey.keyV);
    // The same platform keeps focus across layouts.
    expect(nav.focusedNode?.id, 'platform:2');
    expect(nav.focusId('folder:all'), isTrue);
    await settle(tester);
    // Down the list: All games, Continue playing, Favourites, collections,
    // then the platforms; the focused one shows large beside it.
    for (var i = 0; i < 5; i++) {
      await press(tester, LogicalKeyboardKey.arrowDown);
    }
    expect(nav.focusedNode?.id, 'platform:1');
    expect(find.text('NES'), findsWidgets);
    expect(find.text('1 on this device'), findsOneWidget);
  });

  testWidgets('Select does nothing on a page without a quick menu', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    // Settings has no quick menu (Downloads does: pause all, free up space).
    container.read(shellProvider.notifier).selectTab(ShellTab.settings);
    await settle(tester);
    final nav = container.read(navControllerProvider);
    final before = nav.activeLayer?.scopeId;
    await press(tester, LogicalKeyboardKey.keyV);
    expect(nav.activeLayer?.scopeId, before);
  });
}
