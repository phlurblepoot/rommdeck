import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/home/home_controller.dart';
import 'package:rommdeck/nav/nav_controller.dart';
import 'package:rommdeck/widgets/dialogs.dart';

import '../fakes/fake_bridge.dart';
import '../helpers.dart';

List<String> _edits(FakeBridge b) => b.calls
    .where((c) => c.startsWith('homeEdit') || c.startsWith('homeUndo'))
    .toList();

/// Taps a labelled control inside the open dialog.
Future<void> _tapInDialog(WidgetTester tester, String text) async {
  await tester.tap(
    find
        .descendant(of: find.byType(RdDialogBody), matching: find.text(text))
        .first,
    warnIfMissed: false,
  );
  await settle(tester);
}

Rect _rect(NavController nav, String tile) =>
    nav.activeLayer!.nodes['home:$tile']!.rectOf()!;

void main() {
  testWidgets('Home draws the core layout: widgets, games and folders', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);

    expect(bridge.calls, contains('homeLayout desktop'));
    expect(find.text('Favourites'), findsOneWidget);
    expect(find.text('Recently added'), findsOneWidget);
    expect(find.text('NES'), findsWidgets);
    expect(find.text('RECENTLY PLAYED'), findsOneWidget);

    // Continue playing (top-left) has focus first and plays its game.
    expect(nav.focusedNode?.id, 'home:widget/continue_playing');
    expect(nav.focusInfo.value.label, 'Lantern Keep');
    expect(nav.focusInfo.value.confirmLabel, 'Play');

    // Tiles sit on the cells the core placed them on.
    final cp = _rect(nav, 'widget/continue_playing');
    final a = _rect(nav, 'game/105');
    final b = _rect(nav, 'game/106');
    final nes = _rect(nav, 'platform/1');
    expect(cp.width, closeTo(cp.height, 0.5), reason: '2×2 cells are square');
    expect(cp.width, closeTo(a.width * 2 + (b.top - a.bottom), 0.5));
    expect(a.left, greaterThan(cp.right));
    expect(b.left, a.left);
    expect(b.top, greaterThan(a.bottom));
    expect(nes.top, greaterThan(cp.bottom), reason: 'the platform row');
    expect(_rect(nav, 'widget/recently_played').width, closeTo(cp.width, 0.5));

    // Moving right from the 2×2 tile lands on a game beside it.
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, startsWith('home:game/'));
  });

  testWidgets('a folder opens the Library page the core chose', (tester) async {
    final container = await pumpApp(tester, FakeBridge());
    final nav = container.read(navControllerProvider);
    nav.focusId('home:smart/favorites');
    await press(tester, LogicalKeyboardKey.enter);
    final route = container.read(shellProvider).current;
    expect(
      route,
      isA<GamesRoute>()
          .having((r) => r.favoritesOnly, 'favourites only', isTrue)
          .having((r) => r.title, 'title', 'Favourites'),
    );
  });

  testWidgets('X → Edit Home; A grabs, the d-pad moves, B drops and leaves', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    HomeState home() => container.read(homeControllerProvider);

    nav.focusId('home:game/105');
    await settle(tester);
    await press(tester, LogicalKeyboardKey.keyX);
    await _tapInDialog(tester, 'Edit Home');
    expect(home().editing, isTrue);
    expect(find.text('Done'), findsOneWidget);
    expect(nav.focusedNode?.id, 'home:game/105');

    // A grabs the focused tile; the d-pad moves it, not the focus.
    await press(tester, LogicalKeyboardKey.enter);
    expect(home().grabbed, 'game/105');
    final before = _rect(nav, 'game/105');
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(_edits(bridge), ['homeEdit nudge game/105 down false']);
    expect(home().tile('game/105')?.row, 1);
    expect(nav.focusedNode?.id, 'home:game/105');
    expect(_rect(nav, 'game/105').top, greaterThan(before.top));
    // Later steps of the same grab join its undo step.
    await press(tester, LogicalKeyboardKey.arrowUp);
    expect(_edits(bridge).last, 'homeEdit nudge game/105 up true');

    // B drops the tile, B again leaves edit mode (and Home stays).
    await press(tester, LogicalKeyboardKey.escape);
    expect(home().grabbed, isNull);
    expect(home().editing, isTrue);
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, 'home:game/106', reason: 'focus moves again');
    await press(tester, LogicalKeyboardKey.escape);
    expect(home().editing, isFalse);
    expect(find.text('Done'), findsNothing);
    expect(container.read(shellProvider).current, isA<HomeRoute>());
  });

  testWidgets('the edit menu resizes and removes; Undo brings a tile back', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    container.read(homeControllerProvider.notifier).startEditing();
    await settle(tester);

    nav.focusId('home:game/106');
    await press(tester, LogicalKeyboardKey.keyX);
    await _tapInDialog(tester, 'Make it 2×1');
    expect(_edits(bridge), ['homeEdit resize game/106 twoByOne']);
    final wide = _rect(nav, 'game/106');
    expect(wide.width, greaterThan(_rect(nav, 'game/105').width * 1.5));

    nav.focusId('home:game/106');
    await press(tester, LogicalKeyboardKey.keyX);
    await _tapInDialog(tester, 'Remove from Home');
    expect(_edits(bridge).last, 'homeEdit remove game/106');
    expect(nav.activeLayer!.nodes.containsKey('home:game/106'), isFalse);

    await tapText(tester, 'Undo');
    expect(_edits(bridge).last, 'homeUndo');
    expect(nav.activeLayer!.nodes.containsKey('home:game/106'), isTrue);
  });

  testWidgets('the add picker adds a tile near the last focused one', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    container.read(homeControllerProvider.notifier).startEditing();
    await settle(tester);
    nav.focusId('home:game/105');
    await settle(tester);

    await tapText(tester, 'Add tile');
    expect(find.text('Add to Home'), findsOneWidget);
    expect(bridge.calls, contains('homeAddOptions null'));
    // Already on Home: shown, but cannot be added again.
    await _tapInDialog(tester, 'Favourites');
    expect(_edits(bridge), isEmpty);
    await _tapInDialog(tester, 'Never played');
    expect(_edits(bridge), ['homeEdit add smart/neverPlayed near 2,0']);
    expect(find.text('Add to Home'), findsNothing);
    expect(
      nav.activeLayer!.nodes.containsKey('home:smart/neverPlayed'),
      isTrue,
    );
  });

  testWidgets('zoom and Page Mode from the edit bar', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    container.read(homeControllerProvider.notifier).startEditing();
    await settle(tester);

    await tapText(tester, 'Fewer rows');
    expect(bridge.calls.last, 'homeSetZoom 5');
    expect(container.read(homeControllerProvider).layout?.rows, 2);
    expect(find.text('2 rows'), findsOneWidget);

    await tapText(tester, 'Pages: off');
    expect(bridge.calls.last, 'homeSetScrollMode paged');
    // (also in the focus pill and the hint bar)
    expect(find.text('Pages: on'), findsWidgets);
    expect(find.text('Pages: off'), findsNothing);
  });

  testWidgets('dragging a tile with the mouse moves it cell by cell', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    container.read(homeControllerProvider.notifier).startEditing();
    await settle(tester);

    final start = _rect(nav, 'game/105');
    final step = _rect(nav, 'game/106').top - start.top;
    final gesture = await tester.startGesture(
      start.center,
      kind: PointerDeviceKind.mouse,
    );
    await gesture.moveBy(const Offset(12, 0));
    await tester.pump();
    // Less than half a cell: still its own cell, nothing sent yet.
    expect(_edits(bridge), isEmpty);
    await gesture.moveBy(Offset(step - 12, 0));
    await tester.pump();
    await gesture.moveBy(Offset(0, step));
    await tester.pump();
    await gesture.up();
    await settle(tester);
    expect(_edits(bridge), [
      'homeEdit move game/105 3 0 false',
      'homeEdit move game/105 3 1 true',
    ]);
    expect(nav.focusedNode?.id, 'home:game/105');
  });

  testWidgets('Page Mode: focus on another page scrolls to that whole page', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    final nav = container.read(navControllerProvider);
    final home = container.read(homeControllerProvider.notifier);
    await home.setScrollMode(HomeScrollMode.paged);
    // A tile on page 2 (columns 6 to 11).
    await home.add(
      const HomeTileRef.smartFolder(folder: HomeSmartFolder.installed),
    );
    await settle(tester);
    expect(container.read(homeControllerProvider).layout?.columns, 7);

    final scrollable = tester.state<ScrollableState>(
      find.descendant(
        of: find.byKey(const PageStorageKey('home/grid')),
        matching: find.byType(Scrollable),
      ),
    );
    expect(scrollable.position.pixels, 0);
    nav.focusId('home:widget/recently_played');
    await settle(tester);
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 'home:smart/installed');
    expect(
      scrollable.position.pixels,
      scrollable.position.viewportDimension,
      reason: 'exactly one page along',
    );
    await press(tester, LogicalKeyboardKey.arrowLeft);
    expect(scrollable.position.pixels, 0);
  });
}
