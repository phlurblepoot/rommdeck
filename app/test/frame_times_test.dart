import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show Scrollable;
import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/pages/settings_page.dart' show kAppVersion;
import 'package:rommdeck/shell/bottom_bar.dart';
import 'package:rommdeck/theme/frame_times.dart';

import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// A frame whose vsync is at [atMs] and which built in [buildMs] and
/// rastered in [rasterMs].
FrameTiming _frame(int atMs, {int buildMs = 2, int rasterMs = 5}) {
  final at = atMs * 1000;
  return FrameTiming(
    vsyncStart: at,
    buildStart: at,
    buildFinish: at + buildMs * 1000,
    rasterStart: at + buildMs * 1000,
    rasterFinish: at + (buildMs + rasterMs) * 1000,
    rasterFinishWallTime: at + (buildMs + rasterMs) * 1000,
  );
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('the meter', () {
    late List<PageFrames> sent;
    late int ends;
    late FrameTimesMeter meter;

    setUp(() {
      sent = [];
      ends = 0;
      final bridge = FakeBridge();
      meter = FrameTimesMeter(
        record: (frames) {
          sent.add(frames);
          return bridge.recordPageFrames(frames);
        },
        end: () => ends++,
        refreshRate: () => 120,
      );
    });
    tearDown(() => meter.dispose());

    test('off, it sends nothing', () {
      meter.addTimings([_frame(0), _frame(16)]);
      expect(sent, isEmpty);
      expect(meter.live.value, isNull);
    });

    test('frames go to the page that was on screen at their vsync', () {
      meter.on = true;
      meter.enterPage('home', 0);
      meter.enterPage('games/grid', 100000);
      // Entering the same page again changes nothing.
      meter.enterPage('games/grid', 150000);
      meter.addTimings([
        _frame(50, buildMs: 3, rasterMs: 7),
        _frame(66),
        _frame(100),
        _frame(116),
        _frame(133),
      ]);
      // (page, frames, first build µs, first raster µs, first vsync µs)
      final table = [
        ('home', 2, 3000, 7000, 50000),
        ('games/grid', 3, 2000, 5000, 100000),
      ];
      expect(sent, hasLength(table.length));
      for (final (i, (page, n, build, raster, vsync)) in table.indexed) {
        expect(sent[i].page, page);
        expect(sent[i].buildUs, hasLength(n));
        expect(sent[i].buildUs.first, build, reason: page);
        expect(sent[i].rasterUs.first, raster, reason: page);
        expect(sent[i].vsyncUs.first.toInt(), vsync, reason: page);
        expect(sent[i].refreshHz, 120);
      }
      expect(meter.page, 'games/grid');
      expect(meter.live.value?.page, 'games/grid');
    });

    test('the overlay never redraws for a lone frame, and at most four '
        'times a second', () {
      meter.on = true;
      meter.enterPage('home', 0);
      // (batch frames at ms, overlay updated)
      final script = [
        ([0, 16, 33], true),
        ([300], false), // a lone frame: likely the overlay's own
        ([316, 333], true),
        ([350, 366], false), // within 250 ms of the last update
        ([600, 616, 633], true),
      ];
      for (final (frames, updated) in script) {
        final before = meter.live.value;
        meter.addTimings([for (final ms in frames) _frame(ms)]);
        expect(
          !identical(meter.live.value, before),
          updated,
          reason: '$frames',
        );
      }
      expect(sent, hasLength(script.length), reason: 'every batch is sent');
    });

    test('turning it off ends the visit and clears the overlay', () {
      meter.on = true;
      meter.enterPage('home', 0);
      meter.addTimings([_frame(0), _frame(16)]);
      expect(meter.live.value, isNotNull);
      meter.paused();
      expect(ends, 1);
      meter.on = false;
      expect(ends, 2);
      expect(meter.live.value, isNull);
      // Paused while off: nothing to end.
      meter.paused();
      expect(ends, 2);
    });
  });

  testWidgets('Settings → About switches frame times on: the overlay shows '
      'the page, and the shell names each page with its layout', (
    tester,
  ) async {
    final bridge = FakeBridge();
    final container = await pumpApp(
      tester,
      bridge,
      size: const Size(1280, 2400),
    );
    final meter = container.read(frameTimesMeterProvider);
    expect(meter.page, 'home');
    expect(find.text('Frame times: waiting for frames'), findsNothing);

    await tester.tap(
      find.descendant(
        of: find.byType(ShellTabBar),
        matching: find.text('Settings'),
      ),
    );
    await settle(tester);
    expect(meter.page, 'settings');
    await tester.scrollUntilVisible(
      find.text('Show frame times'),
      300,
      scrollable: find.byType(Scrollable).first,
    );
    await settle(tester);
    await tapText(tester, 'Show frame times');
    expect(container.read(frameTimesOnProvider), isTrue);
    expect(meter.on, isTrue);
    expect(find.text('Frame times: waiting for frames'), findsOneWidget);

    // Frames drawn on Settings show in the overlay.
    final now =
        SchedulerBinding.instance.currentSystemFrameTimeStamp.inMilliseconds;
    meter.addTimings([_frame(now + 50), _frame(now + 66, rasterMs: 9)]);
    await settle(tester);
    expect(bridge.pageFrameCalls, contains('settings 2'));
    expect(find.textContaining('settings · 60 Hz'), findsOneWidget);

    // The library's root and a games page carry their layouts.
    await press(tester, LogicalKeyboardKey.keyQ);
    await press(tester, LogicalKeyboardKey.keyQ);
    expect(meter.page, 'library/grid');

    // A long press on the version turns it off again; the visit ends.
    await press(tester, LogicalKeyboardKey.keyE);
    await press(tester, LogicalKeyboardKey.keyE);
    await tester.longPress(find.text(kAppVersion).first);
    await settle(tester);
    expect(container.read(frameTimesOnProvider), isFalse);
    expect(bridge.pageFrameCalls.last, 'end');
    expect(find.textContaining('settings · 60 Hz'), findsNothing);
  });
}
