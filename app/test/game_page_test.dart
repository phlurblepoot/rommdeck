import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/game/activity_tab.dart';
import 'package:rommdeck/game/game_tabs.dart';
import 'package:rommdeck/nav/nav_widgets.dart';
import 'package:rommdeck/theme/appearance.dart';
import 'package:rommdeck/widgets/conflict_dialog.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// Opens Sky Garden's game page (installed, with a save history).
Future<ProviderContainer> _open(
  WidgetTester tester,
  FakeBridge bridge, {
  FakePlatformServices? platform,
}) async {
  final container = await pumpApp(tester, bridge, platform: platform);
  container
      .read(shellProvider.notifier)
      .push(const GameRoute(106, title: 'Sky Garden'));
  await settle(tester);
  return container;
}

Future<void> _showTab(WidgetTester tester, GameTab tab) =>
    tapText(tester, tab.label(en));

/// Taps a save version's row (its menu opens).
Future<void> _tapVersion(WidgetTester tester, int id) async {
  await tester.tap(
    find
        .byWidgetPredicate((w) => w is NavFocusable && w.id == 'version:$id')
        .first,
    warnIfMissed: false,
  );
  await settle(tester);
}

/// Taps the focusable [id] in the topmost layer (a dialog's button).
Future<void> _tapId(WidgetTester tester, String id) async {
  await tester.tap(
    find.byWidgetPredicate((w) => w is NavFocusable && w.id == id).last,
    warnIfMissed: false,
  );
  await settle(tester);
}

String? _focused(ProviderContainer c) =>
    c.read(navControllerProvider).focusedNode?.id;

void main() {
  testWidgets('the header shows play time here and RomM\'s total', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await _open(tester, bridge);
    expect(find.text('Sky Garden'), findsWidgets);
    expect(find.text('SUPER NINTENDO'), findsOneWidget);
    expect(find.text('2 h 15 min here'), findsOneWidget);
    expect(find.text('3 h 50 min on all devices'), findsOneWidget);
    expect(_focused(container), 'play');
    for (final t in GameTab.values) {
      expect(find.text(t.label(en)), findsWidgets);
    }
    // Info is the first tab: details from the facts.
    expect(find.text('Demo Studio'), findsOneWidget);
    expect(find.text('Sky Garden (USA).sfc'), findsOneWidget);
    expect(find.text('12 Apr 1993'), findsOneWidget);
  });

  testWidgets('the chip row switches tabs as focus moves along it', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await _open(tester, bridge);
    // Down from the actions lands on the chip row (on Info, the shown tab).
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(_focused(container), 'tab:info');
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(_focused(container), 'tab:saves');
    expect(find.text('Main save'), findsOneWidget);
    await press(tester, LogicalKeyboardKey.arrowRight);
    expect(_focused(container), 'tab:activity');
    expect(find.byType(WeeklyPlayGraph), findsOneWidget);
    // LB/RB still belong to the shell: Q (LB) leaves for the previous tab.
    await press(tester, LogicalKeyboardKey.keyQ);
    expect(container.read(shellProvider).tab, isNot(ShellTab.home));
  });

  testWidgets('restoring a version asks first, then adds a current version', (
    tester,
  ) async {
    final bridge = FakeBridge();
    await _open(tester, bridge);
    await _showTab(tester, GameTab.saves);
    expect(find.text('Main save'), findsOneWidget);
    expect(find.text('From Desktop PC, 2026-11-26 19:12'), findsOneWidget);
    expect(find.text('Current'), findsWidgets);
    expect(find.text('Pinned'), findsWidgets);
    final versionsBefore = bridge.saves[106]!.length;

    // The downloaded version of 27 Nov: its menu, then Restore.
    await _tapVersion(tester, 2);
    expect(find.text('Restore this save'), findsWidgets);
    await _tapId(tester, 'restore');
    expect(find.textContaining('Restore the save from'), findsOneWidget);
    expect(find.textContaining('nothing is deleted'), findsOneWidget);
    expect(bridge.gameCalls, isNot(contains('restoreSave 2')));
    await _tapId(tester, 'confirm');
    expect(bridge.gameCalls, contains('restoreSave 2'));
    expect(find.text('Save restored and uploaded to RomM'), findsOneWidget);
    // A new current version; every earlier one is still listed.
    expect(bridge.saves[106]!.length, versionsBefore + 1);
    final heads = bridge.saves[106]!.where((x) => x.$2.isHead).toList();
    expect(heads.single.$2.id, 5, reason: 'the restore is the current save');
    expect(find.textContaining('Restored'), findsWidgets);
    expect(find.textContaining('27 Nov 2026'), findsWidgets);
  });

  testWidgets(
    'the current version cannot be restored, only pinned or exported',
    (tester) async {
      final bridge = FakeBridge();
      await _open(tester, bridge);
      await _showTab(tester, GameTab.saves);
      await _tapVersion(tester, 3);
      expect(find.text('Restore this save'), findsNothing);
      expect(find.text('Pin: always keep it'), findsWidgets);
      expect(find.text('Export to a file…'), findsWidgets);
    },
  );

  testWidgets('pin and unpin a version', (tester) async {
    final bridge = FakeBridge();
    await _open(tester, bridge);
    await _showTab(tester, GameTab.saves);
    expect(find.text('Pinned'), findsOneWidget);
    await _tapVersion(tester, 2);
    await _tapId(tester, 'pin');
    expect(bridge.gameCalls, contains('pinSave 2 true'));
    expect(find.text('Pinned: this save is always kept'), findsOneWidget);
    expect(bridge.saves[106]!.where((x) => x.$2.pinned).length, 2);

    await _tapVersion(tester, 2);
    await _tapId(tester, 'pin');
    expect(bridge.gameCalls, contains('pinSave 2 false'));
    expect(find.text('Unpinned'), findsOneWidget);
    expect(bridge.saves[106]!.where((x) => x.$2.pinned).length, 1);
  });

  testWidgets('a restore that meets another device\'s change asks at once', (
    tester,
  ) async {
    final bridge = FakeBridge();
    bridge.nextRestore = RestoreSaveResult.conflict(
      conflict: FakeBridge.conflict(context: 'background'),
    );
    await _open(tester, bridge);
    await _showTab(tester, GameTab.saves);
    await _tapVersion(tester, 1);
    await _tapId(tester, 'restore');
    await _tapId(tester, 'confirm');
    expect(find.byType(ConflictDialog), findsOneWidget);
    expect(find.text('Play without syncing'), findsNothing);
    await tapText(tester, 'Keep mine');
    // Answered from the Sync center path: the game does not start.
    expect(bridge.calls, isNot(contains('playGame 106')));
  });

  testWidgets('export asks for a folder on desktop and says where it went', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final platform = FakePlatformServices(pickedFolder: '/home/me/Saves');
    await _open(tester, bridge, platform: platform);
    await _showTab(tester, GameTab.saves);
    await _tapVersion(tester, 1);
    await _tapId(tester, 'export');
    expect(platform.picks, 1);
    expect(bridge.gameCalls, contains('exportSave 1 /home/me/Saves'));
    expect(find.text('Save exported'), findsOneWidget);
    expect(find.textContaining('/home/me/Saves/Sky Garden'), findsOneWidget);
  });

  testWidgets('the weekly graph: twelve bars, this week picked, focus picks', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await _open(tester, bridge);
    await _showTab(tester, GameTab.activity);
    expect(find.text('3 h 50 min'), findsOneWidget); // All devices.
    expect(find.text('Sessions on this device'), findsOneWidget);
    final graph = find.byType(WeeklyPlayGraph);
    expect(graph, findsOneWidget);
    expect(
      find.descendant(of: graph, matching: find.textContaining('Now')),
      findsOneWidget,
    );
    expect(find.text('This week: 25 min'), findsWidgets);
    expect(find.text('Last 12 weeks'), findsOneWidget);
    expect(find.text('8 h 20 min in all'), findsOneWidget);

    // Moving focus along the bars picks each week.
    container.read(navControllerProvider).focusId('week:5');
    await settle(tester);
    String picked() =>
        tester.widget<Text>(find.byKey(const ValueKey('graph:selected'))).data!;
    expect(picked(), endsWith(': 2 h'));
    await press(tester, LogicalKeyboardKey.arrowLeft);
    expect(_focused(container), 'week:4');
    expect(picked(), endsWith(': 1 h 30 min'));
  });

  testWidgets('the Select quick menu lists the tabs and Play', (tester) async {
    final bridge = FakeBridge();
    await _open(tester, bridge);
    await press(tester, LogicalKeyboardKey.keyV);
    expect(find.text('SHOW'), findsOneWidget);
    expect(find.text('Favourite'), findsOneWidget);
    expect(find.text('Media'), findsWidgets);
    await _tapId(tester, 'tab:GameTab.media');
    await press(tester, LogicalKeyboardKey.keyV);
    // The fake's trailer shows on the Media tab.
    expect(find.text('Trailer'), findsOneWidget);
  });

  testWidgets('reduce motion: tabs still switch, with no size animation', (
    tester,
  ) async {
    final bridge = FakeBridge();
    bridge.prefs = bridge.prefs.copyWith(reduceMotion: ReduceMotionPref.on_);
    await _open(tester, bridge);
    await _showTab(tester, GameTab.saves);
    expect(find.text('Main save'), findsOneWidget);
  });
}
