import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/nav/input_mode.dart';
import 'package:rommdeck/search/search_controller.dart';
import 'package:rommdeck/shell/quick_menu.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

Future<ProviderContainer> _openSearch(
  WidgetTester tester,
  FakeBridge bridge,
) async {
  final container = await pumpApp(tester, bridge);
  container.read(shellProvider.notifier).openSearch();
  await settle(tester);
  expect(container.read(shellProvider).current, isA<SearchRoute>());
  return container;
}

Future<void> _type(WidgetTester tester, String text) async {
  await tester.enterText(find.byType(TextField).first, text);
  // Past the debounce.
  await settle(tester, const Duration(milliseconds: 400));
}

List<String> _searches(FakeBridge b) =>
    b.calls.where((c) => c.startsWith('search ')).toList();

void main() {
  setUp(() => InputModes.note(InputMode.pointer));

  testWidgets('results come grouped: platforms, then games, ranked', (
    tester,
  ) async {
    final bridge = FakeBridge();
    await _openSearch(tester, bridge);
    await _type(tester, 'super');
    // The platform by name, and its games (the fake matches platform names
    // too, as the index does).
    expect(find.text('Platforms'), findsOneWidget);
    expect(find.text('Super Nintendo'), findsWidgets);
    expect(find.text('Games'), findsOneWidget);
    expect(find.text('3 games'), findsOneWidget);
    for (final name in ['Harbor Lights', 'Sky Garden', 'Crystal Courier']) {
      expect(find.text(name), findsWidgets, reason: name);
    }
    // A collection by name.
    await _type(tester, 'couch');
    expect(find.text('Collections'), findsOneWidget);
    expect(find.text('Couch co-op'), findsWidgets);
  });

  testWidgets('typing is debounced: one search once typing pauses', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await _openSearch(tester, bridge);
    final notifier = container.read(searchProvider.notifier);
    for (final t in ['s', 'sk', 'sky']) {
      notifier.setText(t);
      await tester.pump(const Duration(milliseconds: 50));
    }
    await settle(tester, const Duration(milliseconds: 400));
    expect(_searches(bridge), ['search "sky" null false false 0']);
    expect(find.text('Sky Garden'), findsWidgets);
  });

  testWidgets('filters from the Select quick menu narrow the results', (
    tester,
  ) async {
    final bridge = FakeBridge();
    await _openSearch(tester, bridge);
    await _type(tester, 'super');
    expect(find.text('3 games'), findsOneWidget);
    // Leave the field, then Select opens the page's quick menu.
    await press(tester, LogicalKeyboardKey.escape);
    await press(tester, LogicalKeyboardKey.keyV);
    expect(find.byType(QuickMenuSource), findsWidgets);
    expect(find.text('Installed only'), findsOneWidget);
    await tapText(tester, 'Installed only');
    expect(_searches(bridge).last, 'search "super" null true false 0');
    // Crystal Courier is not installed.
    await press(tester, LogicalKeyboardKey.escape);
    expect(find.text('2 games'), findsOneWidget);
    expect(find.text('Installed'), findsWidgets); // the filter chip
    // Favourites too: no game is both, but the platform still matches.
    await press(tester, LogicalKeyboardKey.keyV);
    await tapText(tester, 'Favourites only');
    await press(tester, LogicalKeyboardKey.escape);
    expect(find.text('Platforms'), findsOneWidget);
    expect(
      find.textContaining('No games match "super" with these filters'),
      findsOneWidget,
    );
    // Nothing at all.
    await _type(tester, 'zzz');
    expect(find.text('Nothing matches "zzz"'), findsOneWidget);
    expect(find.textContaining('Filters are on'), findsOneWidget);
  });

  testWidgets('opening a result remembers the search; Back keeps results', (
    tester,
  ) async {
    final bridge = FakeBridge()..recentSearches = [];
    final container = await _openSearch(tester, bridge);
    await _type(tester, 'sky');
    await tapText(tester, 'Sky Garden');
    expect(container.read(shellProvider).current, isA<GameRoute>());
    expect(bridge.calls, contains('searchRemember sky'));
    await press(tester, LogicalKeyboardKey.escape);
    expect(container.read(shellProvider).current, isA<SearchRoute>());
    expect(find.text('Sky Garden'), findsWidgets);
    // A new search (Y again from elsewhere) starts empty, with the recent
    // search offered.
    await press(tester, LogicalKeyboardKey.escape);
    container.read(shellProvider.notifier).openSearch();
    await settle(tester);
    expect(find.text('Recent searches'), findsOneWidget);
    await tapText(tester, 'sky');
    expect(find.text('Sky Garden'), findsWidgets);
  });

  testWidgets('a platform result opens its games page', (tester) async {
    final bridge = FakeBridge();
    final container = await _openSearch(tester, bridge);
    await _type(tester, 'nes');
    await tester.tap(find.text('NES').first, warnIfMissed: false);
    await settle(tester);
    final route = container.read(shellProvider).current;
    expect(route, isA<GamesRoute>().having((r) => r.platformId, 'id', 1));
  });

  testWidgets('works with the controller alone', (tester) async {
    final bridge = FakeBridge()..recentSearches = [];
    final container = await pumpApp(tester, bridge);
    Future<void> pad(NavAction a) async {
      bridge.emit(AppEvent.nav(action: a));
      await settle(tester, const Duration(milliseconds: 300));
    }

    await pad(NavAction.search);
    // The keyboard is open; type "sky" on it.
    final field = find.byType(TextField).first;
    expect(tester.widget<TextField>(field).controller!.text, '');
    // s: down a row from q, right one. k: right six. y: up a row, left two.
    await pad(NavAction.down);
    await pad(NavAction.right);
    await pad(NavAction.confirm);
    for (var i = 0; i < 6; i++) {
      await pad(NavAction.right);
    }
    await pad(NavAction.confirm);
    await pad(NavAction.up);
    await pad(NavAction.left);
    await pad(NavAction.left);
    await pad(NavAction.confirm);
    expect(tester.widget<TextField>(field).controller!.text, 'sky');
    // Done: focus lands on the first result; A opens it.
    await pad(NavAction.start);
    // The keyboard slides away first.
    await settle(tester);
    final nav = container.read(navControllerProvider);
    expect(nav.focusedNode?.id, 'search-game:106');
    await pad(NavAction.confirm);
    expect(container.read(shellProvider).current, isA<GameRoute>());
  });
}
