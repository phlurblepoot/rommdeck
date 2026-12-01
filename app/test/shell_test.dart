import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show SizedBox;
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/shell/bottom_bar.dart';
import 'package:rommdeck/theme/appearance.dart';

import 'fakes/fake_appearance.dart';
import 'fakes/fake_bridge.dart';
import 'helpers.dart';

void main() {
  /// Every hint shows (the default, contextual, hides Back and Confirm).
  FakeBridge alwaysHints() => FakeBridge()
    ..prefs = FakeAppearance.defaultPrefs().copyWith(
      buttonHints: () => ButtonHintsPref.always,
    );

  testWidgets(
    'the shell frames Home: status pill, tabs and hints follow focus',
    (tester) async {
      final container = await pumpApp(tester, alwaysHints());
      final nav = container.read(navControllerProvider);

      expect(find.text('RECENTLY PLAYED'), findsOneWidget);
      expect(find.text('Recently added'), findsOneWidget);
      expect(find.text('Favourites'), findsOneWidget);
      for (final tab in ShellTab.values) {
        expect(
          find.descendant(
            of: find.byType(ShellTabBar),
            matching: find.text(tab.label(en)),
          ),
          findsOneWidget,
        );
      }

      // The Continue playing tile takes focus first; its name is in the
      // centre pill and the (A) hint says what Confirm does.
      expect(nav.focusedNode?.id, 'home:widget/continue_playing');
      expect(nav.focusInfo.value.label, 'Lantern Keep');
      final hints = find.byType(ButtonHints);
      expect(
        find.descendant(of: hints, matching: find.text('Play')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: hints, matching: find.text('Options')),
        findsOneWidget,
      );

      // Moving right lands on a game tile beside it.
      await press(tester, LogicalKeyboardKey.arrowRight);
      expect(nav.focusedNode?.id, startsWith('home:game/'));
      expect(nav.focusInfo.value.label, isIn(['Harbor Lights', 'Sky Garden']));
      expect(
        find.descendant(of: hints, matching: find.text('Open')),
        findsOneWidget,
      );
    },
  );

  testWidgets('a Select hint shows while the page offers a quick menu', (
    tester,
  ) async {
    Finder hint(String label) =>
        find.descendant(of: find.byType(BottomBar), matching: find.text(label));
    // (hints mode, Select hint on Home)
    const table = [
      (ButtonHintsPref.always, true),
      (ButtonHintsPref.contextual, true),
      (ButtonHintsPref.off, false),
    ];
    for (final (mode, shown) in table) {
      final container = await pumpApp(
        tester,
        FakeBridge()
          ..recentSearches = []
          ..prefs = FakeAppearance.defaultPrefs().copyWith(
            buttonHints: () => mode,
          ),
      );
      // Home has a quick menu.
      expect(hint('Quick menu'), shown ? findsOneWidget : findsNothing);
      if (!shown) {
        await tester.pumpWidget(const SizedBox());
        continue;
      }
      // Settings has none.
      await press(tester, LogicalKeyboardKey.keyQ);
      expect(container.read(shellProvider).tab, ShellTab.settings);
      expect(hint('Quick menu'), findsNothing);
      // Tapping the hint opens the menu, like Select.
      await press(tester, LogicalKeyboardKey.keyE);
      await tester.tap(hint('Quick menu'));
      await settle(tester);
      expect(find.text('Edit Home'), findsWidgets);
      await press(tester, LogicalKeyboardKey.keyV);
      // Search names its own Select hint (Filters), so there is one only.
      await press(tester, LogicalKeyboardKey.keyY);
      await press(tester, LogicalKeyboardKey.escape);
      expect(container.read(shellProvider).current, isA<SearchRoute>());
      expect(hint('Filters'), findsOneWidget);
      expect(hint('Quick menu'), findsNothing);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('LB/RB (Q/E) cycle the tabs and wrap; taps select a tab', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeBridge());
    ShellTab tab() => container.read(shellProvider).tab;

    await press(tester, LogicalKeyboardKey.keyE);
    expect(tab(), ShellTab.library);
    expect(find.text('Library'), findsWidgets);
    expect(find.text('All games'), findsWidgets);

    await press(tester, LogicalKeyboardKey.keyE);
    expect(tab(), ShellTab.downloads);
    expect(find.text('Nothing downloading'), findsOneWidget);

    await press(tester, LogicalKeyboardKey.keyE);
    expect(tab(), ShellTab.settings);
    expect(find.text('Sign out'), findsOneWidget);

    await press(tester, LogicalKeyboardKey.keyE);
    expect(tab(), ShellTab.home);

    await press(tester, LogicalKeyboardKey.keyQ);
    expect(tab(), ShellTab.settings);

    await tester.tap(
      find.descendant(
        of: find.byType(ShellTabBar),
        matching: find.text('Downloads'),
      ),
    );
    await settle(tester);
    expect(tab(), ShellTab.downloads);

    // Tapping the RB glyph moves on too.
    await tester.tap(find.text('RB'));
    await settle(tester);
    expect(tab(), ShellTab.settings);
  });

  testWidgets('opening a game and going back returns focus to the same tile', (
    tester,
  ) async {
    final container = await pumpApp(tester, alwaysHints());
    final nav = container.read(navControllerProvider);

    await press(tester, LogicalKeyboardKey.arrowRight);
    final tile = nav.focusedNode?.id;
    expect(tile, startsWith('home:game/'));
    await press(tester, LogicalKeyboardKey.enter);
    expect(container.read(shellProvider).current, isA<GameRoute>());
    expect(find.text('Info'), findsOneWidget);
    expect(find.text('Saves'), findsOneWidget);
    // The primary action has focus.
    expect(nav.focusedNode?.id, 'play');
    expect(
      find.descendant(
        of: find.byType(ButtonHints),
        matching: find.text('Back'),
      ),
      findsOneWidget,
    );

    await press(tester, LogicalKeyboardKey.escape);
    expect(container.read(shellProvider).current, isA<HomeRoute>());
    expect(nav.focusedNode?.id, tile);
  });

  testWidgets('Y opens search from any page; Back returns', (tester) async {
    final container = await pumpApp(tester, FakeBridge()..recentSearches = []);
    await press(tester, LogicalKeyboardKey.keyY);
    final route = container.read(shellProvider).current;
    // On top of the tab it was opened from.
    expect(container.read(shellProvider).tab, ShellTab.home);
    expect(route, isA<SearchRoute>());
    expect(find.text('Search your library'), findsOneWidget);
    // From a keyboard the field takes the keys at once: Y types now.
    final key = container.read(shellProvider).pageKey;
    await press(tester, LogicalKeyboardKey.keyY);
    expect(container.read(shellProvider).pageKey, key);
    // Escape leaves the field, then Back leaves the page.
    await press(tester, LogicalKeyboardKey.escape);
    await press(tester, LogicalKeyboardKey.escape);
    expect(container.read(shellProvider).current, isA<HomeRoute>());
  });

  testWidgets('notices show as toasts and sessions show Now playing', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);

    bridge.emit(
      const AppEvent.notice(
        level: NoticeLevel.success,
        notice: Notice.saveUploaded(),
      ),
    );
    await settle(tester);
    expect(find.text('Save synced to RomM'), findsOneWidget);

    bridge.emit(const AppEvent.sessionStarted(gameId: 106));
    await settle(tester);
    expect(find.text('NOW PLAYING'), findsOneWidget);
    expect(
      container.read(navControllerProvider).activeLayer?.scopeId,
      'now-playing',
    );

    bridge.emit(const AppEvent.sessionEnded(gameId: 106));
    await settle(tester);
    expect(find.text('NOW PLAYING'), findsNothing);
    // Focus is back on Home and keys reach it again.
    expect(container.read(navControllerProvider).activeLayer?.scopeId, 'home');
    await press(tester, LogicalKeyboardKey.keyE);
    expect(container.read(shellProvider).tab, ShellTab.library);

    // The toast goes away on its own.
    await settle(tester, const Duration(seconds: 5));
    expect(find.text('Save synced to RomM'), findsNothing);
  });

  testWidgets('download progress events update the status bar indicator', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    bridge.emit(
      AppEvent.downloadProgress(
        gameId: 101,
        received: BigInt.from(50),
        total: BigInt.from(100),
      ),
    );
    await settle(tester);
    expect(
      container.read(downloadProgressProvider)[101]?.received,
      BigInt.from(50),
    );
  });
}
