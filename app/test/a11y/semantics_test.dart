// Screen readers (design 05 §5.10): every focusable has a meaningful label
// and the right role, art is left out, and the reading order follows the
// screen. One test per main surface.
import 'dart:ui' show Tristate;

import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show ValueKey;
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/game/game_providers.dart';
import 'package:rommdeck/game/game_tabs.dart';
import 'package:rommdeck/keyboard/on_screen_keyboard.dart';
import 'package:rommdeck/library/library_view.dart';
import 'package:rommdeck/nav/input_mode.dart';

import '../fakes/fake_bridge.dart';
import '../helpers.dart';

/// The one semantics node labelled [label].
SemanticsNode _node(String label) {
  final found = find.semantics.byLabel(label).evaluate().toList();
  expect(found, hasLength(1), reason: '"$label" is one node');
  return found.single;
}

bool _selected(SemanticsNode n) =>
    n.getSemanticsData().flagsCollection.isSelected == Tristate.isTrue;

bool _button(SemanticsNode n) => n.getSemanticsData().flagsCollection.isButton;

bool _live(SemanticsNode n) =>
    n.getSemanticsData().flagsCollection.isLiveRegion;

/// Every label a screen reader meets, in reading order.
List<String> _reading(WidgetTester tester) => [
  for (final n in tester.semantics.simulatedAccessibilityTraversal())
    if (n.label.isNotEmpty) n.label,
];

void main() {
  setUp(() => InputModes.note(InputMode.controller));
  tearDown(() => InputModes.note(InputMode.pointer));

  testWidgets('Home: tiles say what they are, open as buttons, offer '
      'Options, and read in screen order', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpApp(tester, FakeBridge());

    // A game tile: name, platform, install state and what needs the
    // player, as one button with Options.
    expect(
      _node('Harbor Lights, Super Nintendo, installed, save conflict'),
      isSemantics(
        isButton: true,
        isFocusable: true,
        hasTapAction: true,
        hasLongPressAction: true,
        customActions: [CustomSemanticsAction(label: en.a11yOptionsAction)],
      ),
    );
    // Folders say how many games they hold.
    expect(
      _node('Super Nintendo, 3 games'),
      isSemantics(isButton: true, hasTapAction: true),
    );
    // A widget card reads its content: the game to continue.
    expect(
      _node('Continue playing, Lantern Keep, NES, installed'),
      isSemantics(isButton: true),
    );
    // The art and captions inside tiles are not read again on their own.
    expect(find.semantics.byLabel('Harbor Lights'), findsNothing);
    expect(find.semantics.byLabel('HARBOR LIGHTS'), findsNothing);

    // Reading order: the status bar, then Home's tiles top to bottom and
    // left to right in each band of rows, then the tab bar and hints.
    final order = _reading(tester);
    int at(String label) {
      final i = order.indexWhere((l) => l.startsWith(label));
      expect(i, isNot(-1), reason: '"$label" is read');
      return i;
    }

    expect(at('Activity'), lessThan(at('Continue playing, Lantern Keep')));
    expect(at('Continue playing, Lantern Keep'), lessThan(at('Harbor Lights')));
    expect(at('Harbor Lights'), lessThan(at('Sky Garden')));
    expect(at('Sky Garden'), lessThan(at('Super Nintendo, 3 games')));
    expect(at('Super Nintendo, 3 games'), lessThan(at('NES, 2 games')));
    expect(at('NES, 2 games'), lessThan(at(en.tabHome)));

    // The tab bar: buttons, the current one selected.
    expect(_node(en.tabHome), isSemantics(isButton: true, isSelected: true));
    expect(
      _node(en.tabLibrary),
      isSemantics(isButton: true, isSelected: false),
    );
    handle.dispose();
  });

  testWidgets('the focused tile is read once, not twice from its raised '
      'copy', (tester) async {
    final handle = tester.ensureSemantics();
    final container = await pumpApp(tester, FakeBridge());
    final nav = container.read(navControllerProvider);
    expect(nav.focusId('home:game/106'), isTrue);
    await settle(tester);
    expect(
      _node('Sky Garden, Super Nintendo, installed'),
      isSemantics(isFocused: true, isButton: true),
    );
    handle.dispose();
  });

  testWidgets('the Library grid: each game is one labelled button', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    final container = await pumpApp(tester, FakeBridge());
    const snes = GamesRoute(title: 'Super Nintendo', platformId: 2);
    container.read(shellProvider.notifier)
      ..selectTab(ShellTab.library)
      ..push(snes);
    await settle(tester);
    await container
        .read(pageLayoutChoicesProvider.notifier)
        .choose(gamesPageId(snes), GamesLayout.grid.name);
    await settle(tester);
    expect(
      _node('Crystal Courier, Super Nintendo, not downloaded, favourite'),
      isSemantics(isButton: true, hasTapAction: true),
    );
    expect(
      _node('Sky Garden, Super Nintendo, installed'),
      isSemantics(isButton: true),
    );
    // The page's toolbar button is a button too.
    expect(
      _node(en.gamesSortAndView),
      isSemantics(isButton: true, hasTapAction: true),
    );
    handle.dispose();
  });

  testWidgets('the game page: tabs are selected or not, and say when a '
      'conflict waits', (tester) async {
    final handle = tester.ensureSemantics();
    final bridge = FakeBridge()..saveConflicts = [FakeBridge.conflict()];
    final container = await pumpApp(tester, bridge);
    container
        .read(shellProvider.notifier)
        .push(const GameRoute(105, title: 'Harbor Lights'));
    await settle(tester);
    expect(
      _node(en.gameTabInfo),
      isSemantics(isSelected: true, isButton: true),
    );
    expect(
      _node('${en.gameTabSaves}, ${en.a11yTabAlerts(1)}'),
      isSemantics(isSelected: false, isButton: true),
    );
    container.read(gameTabProvider(105).notifier).show(GameTab.activity);
    await settle(tester);
    // ("Activity" also names the LT panel's button in the status bar.)
    expect(
      find.semantics.byPredicate(
        (n) => n.label == en.gameTabActivity && _selected(n),
      ),
      findsOneWidget,
    );
    expect(_node(en.gameTabInfo), isSemantics(isSelected: false));
    // The header's buttons.
    expect(_node(en.gamePlay), isSemantics(isButton: true));
    expect(_node(en.gameAddFavourite), isSemantics(isButton: true));
    handle.dispose();
  });

  testWidgets('the on-screen keyboard: keys read as their character or '
      'what they do; Shift says whether it is on', (tester) async {
    final handle = tester.ensureSemantics();
    final bridge = FakeBridge();
    await pumpApp(tester, bridge);
    // Y on a controller opens search with its keyboard.
    bridge.emit(const AppEvent.nav(action: NavAction.search));
    await settle(tester);
    expect(find.byType(OnScreenKeyboard), findsOneWidget);
    // The keys (their names are also the button hints under them).
    SemanticsNode key(String id) =>
        tester.getSemantics(find.byKey(ValueKey('osk-key-$id')));
    expect(
      key('q'),
      isSemantics(label: 'q', isButton: true, hasTapAction: true),
    );
    expect(key('space'), isSemantics(label: en.oskSpace, isButton: true));
    expect(key('backspace'), isSemantics(label: en.oskDelete, isButton: true));
    expect(key('done'), isSemantics(label: en.oskDone, isButton: true));
    expect(
      key('shift'),
      isSemantics(label: en.oskShift, hasToggledState: true, isToggled: false),
    );
    // The field shows what was typed, as a live region.
    await tester.tap(find.byKey(const ValueKey('osk-key-q')));
    await settle(tester);
    expect(
      find.semantics.byPredicate((n) => _live(n) && n.value == 'q'),
      findsOneWidget,
    );
    handle.dispose();
  });

  testWidgets('panels: rows read their details, sections are headings, '
      'choices are selected', (tester) async {
    final handle = tester.ensureSemantics();
    final bridge = FakeBridge()..seedQueue();
    await pumpApp(tester, bridge);

    // LT: the Activity panel.
    await press(tester, LogicalKeyboardKey.keyZ);
    expect(
      find.semantics.byPredicate(
        (n) =>
            n.label.startsWith(en.tabDownloads) &&
            n.getSemanticsData().flagsCollection.isHeader,
      ),
      findsOneWidget,
    );
    expect(
      find.semantics.byPredicate(
        (n) => n.label.startsWith('Midnight Metro, ') && _button(n),
      ),
      findsOneWidget,
    );
    await press(tester, LogicalKeyboardKey.escape);

    // RT: Quick Settings. One-of-many choices are selected or not.
    await press(tester, LogicalKeyboardKey.keyC);
    expect(
      find.semantics.byPredicate(
        (n) => n.label == en.optionSystem && _selected(n),
      ),
      findsWidgets,
    );
    expect(
      find.semantics.byPredicate(
        (n) => n.label == en.optionDark && _button(n) && !_selected(n),
      ),
      findsOneWidget,
    );
    await press(tester, LogicalKeyboardKey.escape);

    // A toast is announced.
    bridge.emit(
      const AppEvent.notice(
        level: NoticeLevel.success,
        notice: Notice.saveUploaded(),
      ),
    );
    await settle(tester);
    expect(find.semantics.byPredicate(_live), findsWidgets);
    handle.dispose();
  });
}
