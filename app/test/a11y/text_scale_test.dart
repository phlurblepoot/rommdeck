// Text scaling (design 05 §5.10): the OS text size is followed up to 2×.
// Every key screen is drawn at 1×, 1.3× and 2×, on the handheld size and
// on a narrow phone, and must lay out without an overflow (golden-free:
// any layout error fails the test).
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show EditableText, Scrollable;
import 'package:rommdeck/app/routes.dart';
import 'package:rommdeck/game/game_providers.dart';
import 'package:rommdeck/game/game_tabs.dart';
import 'package:rommdeck/library/library_view.dart';

import '../fakes/fake_bridge.dart';
import '../helpers.dart';

const _scales = [1.0, 1.3, 2.0];

/// The Thor-like handheld, and a phone held sideways with a controller.
const _sizes = {'handheld': Size(1280, 800), 'phone': Size(915, 412)};

/// Layout errors reported while a test runs, with the widget that caused
/// them.
final _errors = <String>[];

/// Runs [body] recording layout errors instead of failing at the first,
/// so a failure says which widget overflowed. The test binding gets its
/// handler back however [body] ends.
Future<void> _collectingErrors(Future<void> Function() body) async {
  _errors.clear();
  final previous = FlutterError.onError;
  // Described at once: the widgets they name may be gone later.
  FlutterError.onError = (details) => _errors.add(details.toString());
  try {
    await body();
  } finally {
    FlutterError.onError = previous;
  }
}

/// Lets the frame settle, then fails with what overflowed, if anything.
Future<void> _check(WidgetTester tester, String where) async {
  await settle(tester);
  final found = [
    for (final e in _errors)
      e
          .split('\n')
          .where(
            (l) =>
                l.contains('overflowed') ||
                l.contains('error-causing widget') ||
                l.contains('lib/'),
          )
          .join(' | '),
  ];
  _errors.clear();
  if (found.isNotEmpty) fail('$where:\n${found.join('\n')}');
}

/// Scrolls every scrollable on screen to its end and back, so content
/// below the fold is laid out too.
Future<void> _scrollThrough(WidgetTester tester, String where) async {
  final count = find.byType(Scrollable).evaluate().length;
  for (var i = 0; i < count; i++) {
    final s = find.byType(Scrollable);
    // A drag can change the page, and with it the scrollables.
    if (i >= s.evaluate().length) break;
    await tester.drag(s.at(i), const Offset(0, -4000), warnIfMissed: false);
    await _check(tester, '$where (scrolled)');
    if (i >= s.evaluate().length) break;
    await tester.drag(s.at(i), const Offset(0, 4000), warnIfMissed: false);
  }
  await _check(tester, where);
}

/// Taps a button by its text, scrolled into view first (large text pushes
/// buttons below the fold).
Future<void> _tap(WidgetTester tester, String text) async {
  await tester.ensureVisible(find.text(text).first);
  await settle(tester);
  await tapText(tester, text);
}

void main() {
  for (final MapEntry(key: device, value: size) in _sizes.entries) {
    for (final scale in _scales) {
      final at = '$device at ${scale}x';

      testWidgets('the shell, Home, the Library and the game page lay out at '
          '$at', (tester) async {
        tester.platformDispatcher.textScaleFactorTestValue = scale;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        await _collectingErrors(() async {
          final bridge = FakeBridge()..seedQueue();
          final container = await pumpApp(tester, bridge, size: size);
          await _check(tester, 'Home $at');

          // The panels and the main menu.
          for (final key in [
            LogicalKeyboardKey.keyZ,
            LogicalKeyboardKey.keyC,
            LogicalKeyboardKey.keyM,
          ]) {
            await press(tester, key);
            await _scrollThrough(tester, 'panel ${key.keyLabel} $at');
            await press(tester, LogicalKeyboardKey.escape);
          }

          // The Library in each layout.
          final shell = container.read(shellProvider.notifier);
          final layouts = container.read(pageLayoutChoicesProvider.notifier);
          shell.selectTab(ShellTab.library);
          for (final l in PlatformsLayout.values) {
            await layouts.choose(kPlatformsPage, l.name);
            await _scrollThrough(tester, 'Library ${l.name} $at');
          }

          // A platform's games in each layout.
          const snes = GamesRoute(title: 'Super Nintendo', platformId: 2);
          shell.push(snes);
          for (final l in GamesLayout.values) {
            await layouts.choose(gamesPageId(snes), l.name);
            await _scrollThrough(tester, 'games ${l.name} $at');
          }

          // The game page, each tab.
          shell.push(const GameRoute(106, title: 'Sky Garden'));
          await _check(tester, 'game page $at');
          for (final tab in GameTab.values) {
            container.read(gameTabProvider(106).notifier).show(tab);
            await _scrollThrough(tester, 'game page ${tab.name} $at');
          }
          // Its options menu.
          await press(tester, LogicalKeyboardKey.keyX);
          await _check(tester, 'game options $at');
          await press(tester, LogicalKeyboardKey.escape);
        });
      });

      testWidgets('search, Downloads and Settings lay out at $at', (
        tester,
      ) async {
        tester.platformDispatcher.textScaleFactorTestValue = scale;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        await _collectingErrors(() async {
          final bridge = FakeBridge()..seedQueue();
          final container = await pumpApp(tester, bridge, size: size);
          final shell = container.read(shellProvider.notifier);

          shell.openSearch();
          await _check(tester, 'search $at');
          await tester.enterText(find.byType(EditableText).first, 'sky');
          await _scrollThrough(tester, 'search results $at');

          shell.selectTab(ShellTab.downloads);
          await _scrollThrough(tester, 'Downloads $at');
          shell.push(const FreeSpaceRoute());
          await _scrollThrough(tester, 'Free up space $at');

          shell.selectTab(ShellTab.settings);
          await _scrollThrough(tester, 'Settings $at');
        });
      });

      testWidgets('onboarding lays out at $at', (tester) async {
        tester.platformDispatcher.textScaleFactorTestValue = scale;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        await _collectingErrors(() async {
          final bridge = FakeBridge(paired: false);
          await pumpApp(tester, bridge, size: size);
          await _scrollThrough(tester, 'Welcome $at');
          // Each step in turn: Welcome, Server, Pair.
          await _tap(tester, en.welcomeGetStarted);
          await _scrollThrough(tester, 'Server $at');
          await tester.enterText(find.byType(EditableText).first, 'romm.lan');
          await _tap(tester, en.commonContinue);
          await _scrollThrough(tester, 'Pair $at');
          await settle(tester, const Duration(seconds: 7));
          await _scrollThrough(tester, 'Library folder $at');
          await _tap(tester, en.libraryStepUseThisFolder);
          await _scrollThrough(tester, 'Emulators $at');
          await _tap(tester, en.commonContinue);
          await _scrollThrough(tester, 'First sync $at');
        });
      });
    }
  }
}
