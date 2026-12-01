import 'dart:ui';

import 'package:flutter/services.dart';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/core/providers.dart';
import 'package:rommdeck/shell/bottom_bar.dart';
import 'package:rommdeck/theme/appearance.dart';
import 'package:rommdeck/theme/benchmark.dart';
import 'package:rommdeck/theme/frame_monitor.dart';
import 'package:rommdeck/theme/theme.dart';

import 'fakes/fake_appearance.dart';
import 'fakes/fake_bridge.dart';
import 'helpers.dart';

/// A window tall enough for the whole Settings list.
const _tall = Size(1280, 3200);

Future<void> _toSettings(WidgetTester tester) async {
  await tester.tap(
    find.descendant(
      of: find.byType(ShellTabBar),
      matching: find.text('Settings'),
    ),
  );
  await settle(tester);
}

/// A frame that took [ms] milliseconds to build and 1 ms to raster.
FrameTiming _frame(int ms) => FrameTiming(
  vsyncStart: 0,
  buildStart: 0,
  buildFinish: ms * 1000,
  rasterStart: ms * 1000,
  rasterFinish: ms * 1000 + 1000,
  rasterFinishWallTime: ms * 1000 + 1000,
);

/// Panels drawing glass: an enabled backdrop blur.
int _glassPanels(WidgetTester tester) => tester
    .widgetList<BackdropFilter>(find.byType(BackdropFilter))
    .where((b) => b.enabled)
    .length;

BuildContext _shellContext(WidgetTester tester) =>
    tester.element(find.byType(ShellTabBar));

void main() {
  testWidgets('the stored preferences apply at start', (tester) async {
    final bridge = FakeBridge()
      ..prefs = FakeAppearance.defaultPrefs().copyWith(
        themeMode: ThemeModePref.dark,
        motionSpeed: 2,
        reduceMotion: ReduceMotionPref.on_,
      );
    await pumpApp(tester, bridge);
    final context = _shellContext(tester);
    expect(Theme.of(context).brightness, Brightness.dark);
    expect(context.rd.isDark, isTrue);
    // 2× speed halves the 05 §5.8 durations.
    expect(context.motion.medium, const Duration(milliseconds: 110));
    // Reduce motion forced on reaches every widget through MediaQuery.
    expect(MediaQuery.disableAnimationsOf(context), isTrue);
    expect(context.reduceMotion, isTrue);
  });

  testWidgets('Settings changes are stored and apply live', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge, size: _tall);
    await _toSettings(tester);
    expect(find.text('Theme'), findsOneWidget);

    // Light or dark.
    await tapText(tester, 'Dark');
    expect(bridge.prefs.themeMode, ThemeModePref.dark);
    expect(Theme.of(_shellContext(tester)).brightness, Brightness.dark);

    // A theme card: Daybreak's tokens replace Frost's.
    await tapText(tester, 'Daybreak');
    expect(bridge.prefs.theme, 'daybreak');
    expect(container.read(appearanceProvider).light.themeId, 'daybreak');
    expect(_shellContext(tester).radii.panel, 28);

    // Motion speed and reduce motion.
    await tapText(tester, '0.5×');
    expect(bridge.prefs.motionSpeed, 0.5);
    expect(
      _shellContext(tester).motion.medium,
      const Duration(milliseconds: 440),
    );

    // Button hints off hides them; Nintendo layout is stored.
    expect(find.byType(ButtonHints), findsWidgets);
    final hintsRow = find.ancestor(
      of: find.text('Button hints'),
      matching: find.byType(Wrap),
    );
    await tester.tap(
      find.descendant(of: hintsRow, matching: find.text('Off')).first,
      warnIfMissed: false,
    );
    await settle(tester);
    expect(bridge.prefs.buttonHints, ButtonHintsPref.off);
    expect(find.byType(ButtonHints), findsNothing);
    final nintendoRow = find.ancestor(
      of: find.text('Nintendo layout'),
      matching: find.byType(Wrap),
    );
    await tester.tap(
      find.descendant(of: nintendoRow, matching: find.text('On')).first,
      warnIfMissed: false,
    );
    await settle(tester);
    expect(bridge.prefs.nintendoLayout, isTrue);
  });

  testWidgets('performance mode swaps glass for solid panels', (tester) async {
    final bridge = FakeBridge();
    final container = await pumpApp(tester, bridge, size: _tall);
    expect(_glassPanels(tester), greaterThan(0));

    await container
        .read(appearanceProvider.notifier)
        .setPerformanceMode(PerformanceModePref.on_);
    await settle(tester);
    expect(_glassPanels(tester), 0);
    expect(find.byType(BackdropFilter), findsWidgets, reason: 'still mounted');
    expect(_shellContext(tester).tokens.performanceMode, isTrue);
  });

  testWidgets('frame times over budget switch auto mode to solid panels', (
    tester,
  ) async {
    final bridge = FakeBridge()..engageAfterReports = 3;
    final container = await pumpApp(tester, bridge);
    expect(container.read(appearanceProvider).performance.monitoring, isTrue);
    final monitor = FrameMonitor(
      windowSize: bridge.frameWindowSize(),
      report: bridge.reportFrameTimes,
      onStatus: (s) =>
          container.read(appearanceProvider.notifier).performanceChanged(s),
      refreshRate: () => 60,
    )..active = true;
    // Three windows of slow frames (25 ms build at 60 Hz).
    for (var w = 0; w < 3; w++) {
      monitor.addTimings([for (var i = 0; i < 120; i++) _frame(25)]);
      await tester.pump();
    }
    await settle(tester);
    expect(bridge.frameReports, hasLength(3));
    expect(bridge.frameReports.first.frameCostsUs.first, 25000);
    expect(bridge.frameReports.first.refreshHz, 60);
    final perf = container.read(appearanceProvider).performance;
    expect(perf.effective, isTrue);
    expect(perf.monitoring, isFalse);
    expect(monitor.active, isFalse, reason: 'no more reports once engaged');
    expect(_glassPanels(tester), 0);
  });

  testWidgets('the first-run benchmark suggests performance mode', (
    tester,
  ) async {
    final bridge = FakeBridge()
      ..benchmarkDone = false
      ..benchmarkVerdict = BenchmarkVerdict.suggestPerformanceMode;
    final container = await pumpApp(
      tester,
      bridge,
      overrides: [benchmarkEnabledProvider.overrideWithValue(true)],
    );
    // The benchmark runs, records its frames, then asks.
    await settle(tester, kBenchmarkRun + const Duration(seconds: 1));
    expect(
      bridge.appearanceCalls.any((c) => c.startsWith('recordBenchmark')),
      isTrue,
    );
    expect(find.text('Use performance mode?'), findsOneWidget);
    // The suggestion is focused: A (Enter) accepts it.
    await press(tester, LogicalKeyboardKey.enter);
    expect(find.text('Use performance mode?'), findsNothing);
    expect(bridge.prefs.performanceMode, PerformanceModePref.on_);
    expect(container.read(appearanceProvider).performance.effective, isTrue);
    expect(_glassPanels(tester), 0);
  });

  testWidgets('a smooth benchmark asks nothing', (tester) async {
    final bridge = FakeBridge()..benchmarkDone = false;
    await pumpApp(
      tester,
      bridge,
      overrides: [benchmarkEnabledProvider.overrideWithValue(true)],
    );
    await settle(tester, kBenchmarkRun + const Duration(seconds: 1));
    expect(bridge.benchmarkDone, isTrue);
    expect(find.text('Use performance mode?'), findsNothing);
    expect(bridge.prefs.performanceMode, PerformanceModePref.auto);
  });
}
