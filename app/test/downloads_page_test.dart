import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show Scrollable;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/downloads/free_space_page.dart';
import 'package:rommdeck/sound/ui_sounds.dart';
import 'package:rommdeck/theme/appearance.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';
import 'sound/ui_sounds_test.dart' show FakeSoundPlayer;

/// The Downloads page (design 05 §5.5): the queue with speed and time
/// left, reordering by controller and by drag, storage by folder, and
/// "Free up space"; and Settings → Sound and music.
void main() {
  Future<ProviderContainer> openDownloads(
    WidgetTester tester,
    FakeBridge bridge, {
    FakeSoundPlayer? player,
  }) async {
    final container = await pumpApp(
      tester,
      bridge,
      overrides: [
        if (player != null) soundPlayerProvider.overrideWithValue(player),
      ],
    );
    container.read(shellProvider.notifier).selectTab(ShellTab.downloads);
    await settle(tester);
    return container;
  }

  List<int> waitingOrder(FakeBridge bridge) => bridge.waitingOrder;

  /// Taps an item by its text. The status bar's pill repeats the focused
  /// item's label, so the item is the last match.
  Future<void> tapItem(WidgetTester tester, String text) async {
    await tester.tap(find.text(text).last, warnIfMissed: false);
    await settle(tester);
  }

  testWidgets('the queue: running with speed and time left, waiting, failed', (
    tester,
  ) async {
    final bridge = FakeBridge()..seedQueue();
    await openDownloads(tester, bridge);
    expect(find.text('Midnight Metro'), findsWidgets);
    expect(find.textContaining('3.00 MB/s'), findsOneWidget);
    expect(find.textContaining('2 min left'), findsOneWidget);
    expect(find.text('UP NEXT'), findsOneWidget);
    expect(find.textContaining('Paused at 50%'), findsOneWidget);
    expect(find.text('The server stopped answering.'), findsOneWidget);
    expect(
      find.textContaining('1 downloading · 3 waiting · 1 failed'),
      findsOneWidget,
    );
    // Storage: each folder with its games and free space.
    await tester.scrollUntilVisible(
      find.text('SD card'),
      300,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.text('Internal storage'), findsOneWidget);
    expect(find.textContaining('41.0 GB free'), findsOneWidget);
    expect(find.text('Sky Garden'), findsOneWidget);
  });

  testWidgets('reorder by controller: A on the handle, Up, Up, A', (
    tester,
  ) async {
    final bridge = FakeBridge()..seedQueue();
    bridge.prefs = bridge.prefs.copyWith(sounds: true);
    final player = FakeSoundPlayer();
    final container = await openDownloads(tester, bridge, player: player);
    final nav = container.read(navControllerProvider);
    expect(waitingOrder(bridge), [202, 203, 204]);

    expect(nav.focusId('dl:204:move'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(player.played.map((p) => p.$1), contains(UiSound.editPickup));
    await press(tester, LogicalKeyboardKey.arrowUp);
    await press(tester, LogicalKeyboardKey.arrowUp);
    expect(bridge.downloadCalls, isEmpty, reason: 'nothing sent while moving');
    // The handle keeps focus while its row slides.
    expect(nav.focusedNode?.id, 'dl:204:move');
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.downloadCalls, ['move 204 0']);
    expect(waitingOrder(bridge), [204, 202, 203]);
    expect(player.played.map((p) => p.$1), contains(UiSound.editPlace));

    // B puts a grabbed game back without asking the core.
    expect(nav.focusId('dl:203:move'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    await press(tester, LogicalKeyboardKey.arrowUp);
    await press(tester, LogicalKeyboardKey.escape);
    await press(tester, LogicalKeyboardKey.enter);
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.downloadCalls, ['move 204 0']);
    expect(waitingOrder(bridge), [204, 202, 203]);
  });

  testWidgets('reorder by dragging the handle', (tester) async {
    final bridge = FakeBridge()..seedQueue();
    final container = await openDownloads(tester, bridge);
    final handle = container
        .read(navControllerProvider)
        .activeLayer!
        .nodes['dl:202:move']!
        .rectOf()!;
    // Two rows down.
    await tester.dragFrom(handle.center, const Offset(0, 2 * 96.0));
    await settle(tester);
    expect(bridge.downloadCalls, ['move 202 2']);
    expect(waitingOrder(bridge), [203, 204, 202]);
  });

  testWidgets('free up space: pick games, see the space, uninstall', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await openDownloads(tester, bridge);
    await tapItem(tester, 'Free up space');
    expect(find.byType(FreeSpacePage), findsOneWidget);
    expect(container.read(shellProvider).current, const FreeSpaceRoute());
    // Untouched longest first: Sky Garden, Harbor Lights, Lantern Keep.
    final rows = ['Sky Garden', 'Harbor Lights', 'Lantern Keep'];
    final tops = [
      for (final r in rows) tester.getTopLeft(find.text(r).last).dy,
    ];
    expect(tops, orderedEquals([...tops]..sort()));
    expect(find.textContaining('Select the games'), findsOneWidget);

    await tapItem(tester, 'Sky Garden');
    await tapItem(tester, 'Harbor Lights');
    expect(find.text('2 selected · frees 453 MB'), findsOneWidget);

    await tapItem(tester, 'Uninstall');
    expect(find.text('Uninstall 2 games?'), findsOneWidget);
    expect(find.textContaining('This frees 453 MB'), findsOneWidget);
    // The dialog's Uninstall has focus.
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.downloadCalls, ['uninstallGames 106,105']);
    expect(find.text('Freed 453 MB'), findsOneWidget);
    expect(find.text('Sky Garden'), findsNothing);
    // Focus goes back to the list, to the game now untouched longest.
    expect(container.read(navControllerProvider).focusedNode?.id, 'free:100');
    expect(find.text('Lantern Keep'), findsWidgets);

    // Back returns to Downloads.
    await press(tester, LogicalKeyboardKey.escape);
    expect(container.read(shellProvider).current, const DownloadsRoute());
  });

  testWidgets('cancelling the question uninstalls nothing', (tester) async {
    final bridge = FakeBridge();
    final container = await openDownloads(tester, bridge);
    container.read(shellProvider.notifier).push(const FreeSpaceRoute());
    await settle(tester);
    await tapItem(tester, 'Lantern Keep');
    await tapItem(tester, 'Uninstall');
    await press(tester, LogicalKeyboardKey.escape);
    expect(bridge.downloadCalls, isEmpty);
    expect(find.text('1 selected · frees 512 KB'), findsOneWidget);
  });

  testWidgets('settings: sounds start off; turning them on, volume, sample', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final player = FakeSoundPlayer();
    final container = await pumpApp(
      tester,
      bridge,
      overrides: [soundPlayerProvider.overrideWithValue(player)],
    );
    expect(bridge.prefs.sounds, isFalse, reason: 'a first run is quiet');
    container.read(shellProvider.notifier).selectTab(ShellTab.settings);
    await settle(tester);
    final nav = container.read(navControllerProvider);
    await press(tester, LogicalKeyboardKey.arrowDown);
    expect(player.log, isEmpty, reason: 'no audio output while off');
    expect(player.played, isEmpty);
    await tester.scrollUntilVisible(
      find.text('Interface sounds'),
      300,
      scrollable: find.byType(Scrollable).first,
    );
    await settle(tester);

    expect(nav.focusId('sounds:true'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.prefs.sounds, isTrue);
    expect(container.read(appearanceProvider).prefs.sounds, isTrue);
    expect(player.log, ['start 16']);

    expect(nav.focusId('sound-volume:0.4'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(bridge.prefs.soundVolume, 0.4);
    expect(player.played.last, (UiSound.toggle, 0.4));

    expect(nav.focusId('sound-sample'), isTrue);
    await press(tester, LogicalKeyboardKey.enter);
    expect(player.played.last, (UiSound.downloadDone, 0.4));

    // Navigation sounds, thinned when they come fast.
    final before = player.played.length;
    await press(tester, LogicalKeyboardKey.arrowUp);
    expect(player.played.skip(before).map((p) => p.$1), [UiSound.navigate]);
  });
}
