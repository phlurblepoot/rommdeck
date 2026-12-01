import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/nav/nav_controller.dart';
import 'package:rommdeck/shell/activity_panel.dart';
import 'package:rommdeck/shell/bottom_bar.dart';
import 'package:rommdeck/shell/glyphs.dart';
import 'package:rommdeck/shell/shell_state.dart';
import 'package:rommdeck/shell/status_bar.dart';
import 'package:rommdeck/theme/appearance.dart';

import 'fakes/fake_appearance.dart';
import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// The shell of design 05 §5.1: the status bar, the LT/RT/Start panels,
/// button hints in their three modes and the glyphs of each controller
/// family.
void main() {
  String? layer(ProviderContainer container) =>
      container.read(navControllerProvider).activeLayer?.scopeId;

  group('status bar', () {
    testWidgets('shows battery, network, sync waiting and the bell', (
      tester,
    ) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      final bar = find.byType(StatusBar);
      expect(
        find.descendant(of: bar, matching: find.text('76%')),
        findsOneWidget,
      );
      expect(find.byType(NetworkIcon), findsOneWidget);
      // One save waits to upload: the indicator says how many.
      final sync = find.byType(SyncIndicator);
      expect(
        find.descendant(of: sync, matching: find.text('1')),
        findsOneWidget,
      );

      // Battery and network the OS does not report are hidden.
      bridge.emit(
        const AppEvent.deviceStatusChanged(
          status: DeviceStatus(network: NetworkKind.unknown),
        ),
      );
      await settle(tester);
      expect(find.byType(BatteryIndicator), findsNothing);
      expect(find.byType(NetworkIcon), findsNothing);

      bridge.emit(
        const AppEvent.deviceStatusChanged(
          status: DeviceStatus(
            battery: BatteryInfo(percent: 12, charging: false),
            network: NetworkKind.cellular,
          ),
        ),
      );
      await settle(tester);
      expect(find.text('12%'), findsOneWidget);
      expect(find.byType(NetworkIcon), findsOneWidget);

      // A notice rings the bell; opening the centre lists it and reads it.
      bridge.emit(
        const AppEvent.notice(
          level: NoticeLevel.info,
          notice: Notice.saveDownloaded(),
        ),
      );
      await settle(tester);
      expect(container.read(notificationLogProvider).unread, 1);
      await tester.tap(find.bySemanticsLabel(RegExp('Notifications, 1 new')));
      await settle(tester);
      expect(layer(container), 'panel/notifications');
      expect(container.read(notificationLogProvider).unread, 0);
      expect(find.text(en.noticeSaveDownloaded), findsWidgets);
      await press(tester, LogicalKeyboardKey.escape);
      expect(layer(container), 'home');
    });

    testWidgets('the sync indicator follows the status', (tester) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      Future<void> status(SyncState s, {int waiting = 0, int conflicts = 0}) {
        container
            .read(statusProvider.notifier)
            .set(
              AppStatus(
                paired: true,
                online: s != SyncState.offline,
                libraryReady: true,
                demoMode: true,
                sync_: s,
                syncWaiting: waiting,
                syncConflicts: conflicts,
              ),
            );
        return settle(tester);
      }

      final sync = find.byType(SyncIndicator);
      for (final (state, label) in [
        (SyncState.synced, 'Sync: Synced'),
        (SyncState.syncing, 'Sync: Syncing'),
        (SyncState.offline, 'Sync: Offline'),
      ]) {
        await status(state);
        expect(
          find.descendant(of: sync, matching: find.bySemanticsLabel(label)),
          findsOneWidget,
          reason: '$state',
        );
      }
      await status(SyncState.waiting, waiting: 3);
      expect(
        find.descendant(
          of: sync,
          matching: find.bySemanticsLabel('Sync: Waiting to upload, 3'),
        ),
        findsOneWidget,
      );
      await status(SyncState.conflict, conflicts: 2);
      expect(
        find.descendant(
          of: sync,
          matching: find.bySemanticsLabel('Sync: Conflict, 2'),
        ),
        findsOneWidget,
      );
    });
  });

  group('panels', () {
    testWidgets('LT opens Activity; B closes it and focus returns', (
      tester,
    ) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      final nav = container.read(navControllerProvider);
      await press(tester, LogicalKeyboardKey.arrowRight);
      final before = nav.focusedNode?.id;

      await press(tester, LogicalKeyboardKey.keyZ);
      expect(layer(container), 'panel/activity');
      expect(find.text('Activity'), findsOneWidget);
      expect(find.text('Sky Garden'), findsWidgets);
      expect(find.text('1 game waits to sync'), findsOneWidget);

      // Controller-navigable: Down moves through the panel.
      final first = nav.focusedNode?.id;
      await press(tester, LogicalKeyboardKey.arrowDown);
      expect(nav.focusedNode?.id, isNot(first));

      await press(tester, LogicalKeyboardKey.escape);
      expect(layer(container), 'home');
      expect(nav.focusedNode?.id, before);
    });

    testWidgets('Sync now and resolving a conflict, without a launch', (
      tester,
    ) async {
      final bridge = FakeBridge()
        ..syncConflicts = [FakeBridge.conflict(context: 'background')];
      final container = await pumpApp(tester, bridge);
      await press(tester, LogicalKeyboardKey.keyZ);
      expect(find.text('1 save conflict needs you'), findsOneWidget);

      await tapText(tester, 'Sync now');
      expect(bridge.shellCalls, contains('syncNow'));

      await tester.tap(find.byType(ConflictRow));
      await settle(tester);
      expect(layer(container), 'dialog/conflict');
      // Asked from the Sync center: no "Play without syncing".
      expect(find.text('Play without syncing'), findsNothing);
      await tapText(tester, 'Keep mine');
      expect(bridge.shellCalls, contains('resolveSyncConflict 1 keepMine'));
      expect(
        bridge.calls.where((c) => c.startsWith('resolveConflict')),
        isEmpty,
      );
      expect(bridge.calls.where((c) => c.startsWith('play')), isEmpty);
      expect(layer(container), 'panel/activity');
    });

    testWidgets('RT opens Quick Settings, which apply at once', (tester) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      await press(tester, LogicalKeyboardKey.keyC);
      expect(layer(container), 'panel/quick-settings');
      expect(find.text('Quick settings'), findsOneWidget);

      await tapText(tester, 'Dark');
      expect(bridge.prefs.themeMode, ThemeModePref.dark);
      await tapText(tester, 'On');
      expect(bridge.prefs.reduceMotion, ReduceMotionPref.on_);
      await tapText(tester, 'Daybreak');
      expect(bridge.prefs.theme, 'daybreak');

      // RT again closes it; LT inside switches to Activity.
      await press(tester, LogicalKeyboardKey.keyC);
      expect(layer(container), 'home');
      await press(tester, LogicalKeyboardKey.keyC);
      await press(tester, LogicalKeyboardKey.keyZ);
      expect(layer(container), 'panel/activity');
      await press(tester, LogicalKeyboardKey.escape);
      expect(layer(container), 'home');
    });

    testWidgets('Start opens the main menu and its items lead on', (
      tester,
    ) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      await press(tester, LogicalKeyboardKey.keyM);
      expect(layer(container), 'panel/main-menu');
      for (final item in [
        'Settings',
        'Downloads',
        'Sync center',
        'Search',
        'Help and about',
        'Sign out',
      ]) {
        expect(find.text(item), findsWidgets, reason: item);
      }
      // The first item has focus: Settings.
      await press(tester, LogicalKeyboardKey.enter);
      expect(layer(container), 'settings');
      expect(container.read(shellProvider).tab, ShellTab.settings);

      // The rest by controller: Down to the item, then A.
      Future<void> choose(int downs) async {
        await press(tester, LogicalKeyboardKey.keyM);
        for (var i = 0; i < downs; i++) {
          await press(tester, LogicalKeyboardKey.arrowDown);
        }
        await press(tester, LogicalKeyboardKey.enter);
      }

      await choose(2);
      expect(layer(container), 'panel/sync-center');
      expect(find.text('LAST SYNCED'), findsOneWidget);
      expect(find.text('Lantern Keep'), findsWidgets);
      await press(tester, LogicalKeyboardKey.escape);

      await choose(4);
      expect(layer(container), 'panel/help');
      expect(find.text('Quick settings'), findsWidgets);
      await press(tester, LogicalKeyboardKey.escape);

      await choose(3);
      expect(container.read(shellProvider).current, isA<SearchRoute>());
    });
  });

  group('button hints', () {
    List<String> hintLabels(WidgetTester tester) => [
      for (final h in tester.widgetList<ButtonHints>(find.byType(ButtonHints)))
        for (final hint in h.hints) hint.label,
    ];

    for (final (mode, expected) in [
      (ButtonHintsPref.always, ['Back', 'Search', 'Open']),
      (ButtonHintsPref.contextual, ['Search']),
      (ButtonHintsPref.off, <String>[]),
    ]) {
      testWidgets('${mode.name} mode', (tester) async {
        final bridge = FakeBridge()
          ..prefs = FakeAppearance.defaultPrefs().copyWith(
            buttonHints: () => mode,
          );
        final container = await pumpApp(tester, bridge);
        // A platform folder: Back and Confirm (Open) are offered.
        container.read(shellProvider.notifier).selectTab(ShellTab.library);
        await settle(tester);
        await press(tester, LogicalKeyboardKey.enter);
        await settle(tester);
        final labels = hintLabels(tester);
        for (final e in expected) {
          expect(labels, contains(e), reason: '$mode');
        }
        if (mode == ButtonHintsPref.contextual) {
          expect(labels, isNot(contains('Back')));
          expect(labels, isNot(contains('Open')));
        }
        if (mode == ButtonHintsPref.off) {
          expect(labels, isEmpty);
          // The LT/RT glyphs in the status bar are hints too.
          expect(
            find.descendant(
              of: find.byType(StatusBar),
              matching: find.byType(CommandGlyph),
            ),
            findsNothing,
          );
        }
      });
    }

    testWidgets('glyphs follow the controller family and Nintendo layout', (
      tester,
    ) async {
      final bridge = FakeBridge();
      final container = await pumpApp(tester, bridge);
      ButtonGlyph glyph(NavCommand c) =>
          container.read(buttonGlyphsProvider)[navActionFor(c)]!;

      // No pad: Xbox names, as the design's button map.
      expect(glyph(NavCommand.confirm).text, 'A');
      expect(glyph(NavCommand.tabNext).text, 'RB');
      expect(find.text('RB'), findsWidgets);

      bridge.emit(
        const AppEvent.controllerChanged(
          controller: ControllerStatus(
            connected: true,
            family: ControllerFamily.playStation,
            name: 'DualSense',
          ),
        ),
      );
      await settle(tester);
      expect(glyph(NavCommand.confirm).shape, GlyphShape.cross);
      expect(glyph(NavCommand.back).shape, GlyphShape.circle);
      expect(find.text('R1'), findsWidgets);
      expect(
        tester
            .widgetList<ButtonGlyphView>(find.byType(ButtonGlyphView))
            .any((g) => g.glyph.shape == GlyphShape.triangle),
        isTrue,
        reason: 'Search (Y) is the triangle',
      );

      bridge.emit(
        const AppEvent.controllerChanged(
          controller: ControllerStatus(
            connected: true,
            family: ControllerFamily.nintendo,
          ),
        ),
      );
      await settle(tester);
      expect(glyph(NavCommand.confirm).text, 'B');
      await container.read(appearanceProvider.notifier).setNintendoLayout(true);
      await settle(tester);
      expect(glyph(NavCommand.confirm).text, 'A');
      expect(glyph(NavCommand.search).text, 'Y');
      expect(find.text('ZR'), findsWidgets);

      bridge.emit(
        const AppEvent.controllerChanged(
          controller: ControllerStatus(
            connected: true,
            family: ControllerFamily.generic,
          ),
        ),
      );
      await settle(tester);
      final confirm = glyph(NavCommand.confirm);
      expect(confirm.shape, GlyphShape.position);
      expect(confirm.position, FacePosition.right);
      expect(find.text('R1'), findsWidgets);
    });
  });

  testWidgets('a session-end conflict is answered without a relaunch', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge);
    bridge.emit(
      AppEvent.conflictDetected(
        conflict: FakeBridge.conflict(context: 'session_end'),
      ),
    );
    await settle(tester);
    expect(layer(container), 'dialog/conflict');
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.shellCalls, contains('resolveSyncConflict 1 keepMine'));
    expect(bridge.calls.where((c) => c.startsWith('resolveConflict')), isEmpty);
  });
}
