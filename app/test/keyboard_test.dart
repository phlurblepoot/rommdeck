import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/keyboard/keyboard_layout.dart';
import 'package:rommdeck/keyboard/on_screen_keyboard.dart';
import 'package:rommdeck/nav/input_mode.dart';
import 'package:rommdeck/nav/nav_controller.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';
import 'osk_helpers.dart';

void main() {
  setUp(() => InputModes.note(InputMode.pointer));
  tearDown(() => InputModes.note(InputMode.pointer));

  group('layout', () {
    test('d-pad moves wrap at every edge and keep the column', () {
      final grid = OskGrid.of(OskLayout.rows(OskPage.letters));
      // Rows 0–3 have ten keys; row 4: shift, page, space (4 wide),
      // backspace, done.
      final cases = [
        // (from, direction, to)
        (const OskPos(1, 0), NavDirection.left, const OskPos(1, 9)),
        (const OskPos(1, 9), NavDirection.right, const OskPos(1, 0)),
        (const OskPos(0, 4), NavDirection.up, const OskPos(4, 2)),
        (const OskPos(4, 2), NavDirection.down, const OskPos(0, 5)),
        (const OskPos(3, 0), NavDirection.down, const OskPos(4, 0)),
        (const OskPos(3, 9), NavDirection.down, const OskPos(4, 4)),
        (const OskPos(4, 4), NavDirection.up, const OskPos(3, 9)),
        (const OskPos(4, 0), NavDirection.left, const OskPos(4, 4)),
        (const OskPos(2, 3), NavDirection.up, const OskPos(1, 3)),
      ];
      for (final (from, dir, to) in cases) {
        expect(grid.move(from, dir), to, reason: '$from $dir');
      }
      // With a suggestions row of three on top.
      final withRow = OskGrid.of(
        OskLayout.rows(OskPage.letters),
        suggestions: 3,
      );
      expect(
        withRow.move(const OskPos(1, 9), NavDirection.up),
        const OskPos(0, 2),
      );
      expect(
        withRow.move(const OskPos(0, 0), NavDirection.up),
        const OskPos(5, 1),
      );
      expect(withRow.clamp(const OskPos(9, 9)), const OskPos(5, 4));
    });

    test('edits type at the cursor and delete before it', () {
      final cases = [
        (OskEdit.insert('', 0, 0, 'a'), const OskEdit('a', 1)),
        (OskEdit.insert('ac', 1, 1, 'b'), const OskEdit('abc', 2)),
        (OskEdit.insert('abc', 0, 3, 'x'), const OskEdit('x', 1)),
        (OskEdit.insert('ab', -1, -1, 'c'), const OskEdit('abc', 3)),
        (OskEdit.backspace('abc', 3, 3), const OskEdit('ab', 2)),
        (OskEdit.backspace('abc', 1, 1), const OskEdit('bc', 0)),
        (OskEdit.backspace('abc', 0, 0), const OskEdit('abc', 0)),
        (OskEdit.backspace('abc', 0, 2), const OskEdit('c', 0)),
        (OskEdit.backspace('a😀', 3, 3), const OskEdit('a', 1)),
      ];
      for (final (got, want) in cases) {
        expect(got, want);
      }
    });

    test('URL fields have / and : on the letters page', () {
      final url = OskLayout.rows(OskPage.letters, variant: OskVariant.url);
      final keys = url.expand((r) => r).map((k) => k.lower).toSet();
      expect(keys, containsAll(['/', ':', '.']));
      final symbols = OskLayout.rows(OskPage.symbols);
      expect(
        symbols.every((r) => r.fold(0.0, (a, k) => a + k.width) == 10),
        isTrue,
      );
    });
  });

  group('on the search page with a controller', () {
    Future<(FakeBridge, ProviderContainer)> open(WidgetTester tester) async {
      final bridge = FakeBridge()..recentSearches = ['harbor'];
      final container = await pumpApp(tester, bridge);
      // Y on the pad: search opens, and with a controller the keyboard
      // opens at once.
      await pad(tester, bridge, NavAction.search);
      expect(container.read(shellProvider).current, isA<SearchRoute>());
      expect(find.byType(OnScreenKeyboard), findsOneWidget);
      return (bridge, container);
    }

    String field(WidgetTester tester) =>
        tester.widget<TextField>(find.byType(TextField).first).controller!.text;

    testWidgets('types with the d-pad and A, and searches as it goes', (
      tester,
    ) async {
      final (bridge, _) = await open(tester);
      expect(InputModes.mode, InputMode.controller);
      // The suggestions row (recent searches) is on top: focus starts on q.
      final at = await typeWithPad(
        tester,
        bridge,
        'sky',
        from: const OskPos(2, 0),
        suggestions: 1,
      );
      expect(field(tester), 'sky');
      expect(find.text('sky'), findsWidgets); // the preview
      // Debounced: one search for the settled text.
      expect(
        bridge.calls.where((c) => c.startsWith('search "sky"')),
        isNotEmpty,
      );
      // X types a space, B deletes it again.
      await pad(tester, bridge, NavAction.options);
      expect(field(tester), 'sky ');
      await pad(tester, bridge, NavAction.back);
      expect(field(tester), 'sky');
      // Y is shift: one capital, then lower case again.
      await pad(tester, bridge, NavAction.search);
      await typeWithPad(tester, bridge, 'g', from: at, suggestions: 1);
      expect(field(tester), 'skyG');
      // LB moves the cursor left; typing goes there.
      await pad(tester, bridge, NavAction.tabPrev);
      await pad(tester, bridge, NavAction.back);
      expect(field(tester), 'skG');
      // Start is Done: the keyboard closes, the search is remembered and
      // focus moves to the results.
      await pad(tester, bridge, NavAction.start);
      expect(find.byType(OnScreenKeyboard), findsNothing);
      expect(bridge.calls, contains('searchRemember skG'));
    });

    testWidgets('a recent search from the suggestions row, then B closes', (
      tester,
    ) async {
      final (bridge, container) = await open(tester);
      // Up twice from q (past the digits) reaches the suggestions row; A
      // replaces the text with the recent search.
      await pad(tester, bridge, NavAction.up);
      await pad(tester, bridge, NavAction.up);
      await pad(tester, bridge, NavAction.confirm);
      expect(field(tester), 'harbor');
      await settle(tester);
      expect(find.text('Harbor Lights'), findsWidgets);
      // B deletes, one letter at a time; on an empty field it closes.
      for (var i = 0; i < 6; i++) {
        await pad(tester, bridge, NavAction.back);
      }
      expect(field(tester), '');
      expect(find.byType(OnScreenKeyboard), findsOneWidget);
      await pad(tester, bridge, NavAction.back);
      expect(find.byType(OnScreenKeyboard), findsNothing);
      // Focus is back on the field; A opens the keyboard again.
      final nav = container.read(navControllerProvider);
      expect(nav.focusedNode?.id, 'search-field');
      await pad(tester, bridge, NavAction.confirm);
      expect(find.byType(OnScreenKeyboard), findsOneWidget);
    });

    testWidgets('Select switches to symbols; keys can be tapped too', (
      tester,
    ) async {
      final (bridge, _) = await open(tester);
      await pad(tester, bridge, NavAction.select);
      expect(find.text('ABC'), findsOneWidget); // the page key now
      await tester.tap(find.byKey(const ValueKey('osk-key-#')));
      await settle(tester);
      expect(field(tester), '#');
      await tester.tap(find.byKey(const ValueKey('osk-key-backspace')));
      await settle(tester);
      expect(field(tester), '');
    });

    testWidgets('a physical key hands the field to the keyboard', (
      tester,
    ) async {
      final (_, _) = await open(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyM);
      await settle(tester);
      expect(find.byType(OnScreenKeyboard), findsNothing);
      expect(field(tester), 'm');
      expect(InputModes.mode, InputMode.keyboard);
      expect(NavController.isEditingText, isTrue);
    });
  });

  testWidgets('with touch the field takes focus and no keyboard opens', (
    tester,
  ) async {
    final bridge = FakeBridge();
    await pumpApp(tester, bridge);
    // Y from a physical keyboard: the field takes the keys directly.
    await press(tester, LogicalKeyboardKey.keyY);
    expect(InputModes.mode, InputMode.keyboard);
    expect(find.byType(OnScreenKeyboard), findsNothing);
    await tester.tap(find.byType(TextField).first);
    await settle(tester);
    expect(find.byType(OnScreenKeyboard), findsNothing);
    expect(InputModes.mode, InputMode.pointer);
    expect(NavController.isEditingText, isTrue);
  });
}
