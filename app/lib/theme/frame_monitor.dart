import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import 'appearance.dart';

/// Frame times only mean something in profile and release builds; debug
/// builds measure them with `--dart-define=ROMMDECK_FRAME_MONITOR=true`.
const bool kFrameMonitor =
    !kDebugMode || bool.fromEnvironment('ROMMDECK_FRAME_MONITOR');

/// A frame's cost: build and raster run in parallel on different threads,
/// so the slower of the two sets the frame rate.
int frameCostUs(FrameTiming t) =>
    math.max(t.buildDuration.inMicroseconds, t.rasterDuration.inMicroseconds);

/// The refresh rate of the display the app is on (60 when unknown).
double displayRefreshRate() {
  final rate = WidgetsBinding
      .instance
      .platformDispatcher
      .implicitView
      ?.display
      .refreshRate;
  return rate == null || rate <= 0 ? 60 : rate;
}

/// The frame-time monitor (design 05 §5.7): while performance mode is on
/// auto, it collects Flutter's [FrameTiming]s and reports them in windows
/// to the core, which decides whether frame times stayed over budget
/// (`rd_theme::perf`) and logs the decision.
class FrameMonitor {
  FrameMonitor({
    required this.windowSize,
    required this.report,
    required this.onStatus,
    double Function()? refreshRate,
  }) : refreshRate = refreshRate ?? displayRefreshRate;

  final int windowSize;
  final Future<PerformanceStatus> Function(FrameSample sample) report;
  final void Function(PerformanceStatus status) onStatus;
  final double Function() refreshRate;

  final List<int> _costs = [];
  bool _active = false;
  bool _sending = false;
  bool _attached = false;

  /// Whether frames are collected (the core's `monitoring`).
  bool get active => _active;
  set active(bool value) {
    _active = value;
    if (!value) _costs.clear();
  }

  void attach() {
    if (_attached) return;
    _attached = true;
    SchedulerBinding.instance.addTimingsCallback(addTimings);
  }

  void detach() {
    if (!_attached) return;
    _attached = false;
    SchedulerBinding.instance.removeTimingsCallback(addTimings);
  }

  /// Flutter's timings callback; tests call it directly.
  void addTimings(List<FrameTiming> timings) {
    if (!_active) return;
    for (final t in timings) {
      _costs.add(frameCostUs(t));
    }
    if (_costs.length >= windowSize && !_sending) unawaited(_send());
  }

  Future<void> _send() async {
    _sending = true;
    final sample = FrameSample(
      frameCostsUs: Uint32List.fromList(_costs),
      refreshHz: refreshRate(),
    );
    _costs.clear();
    try {
      final status = await report(sample);
      onStatus(status);
      active = status.monitoring;
    } catch (e) {
      debugPrint('RommDeck: could not report frame times ($e)');
    } finally {
      _sending = false;
    }
  }
}

/// Overridden in tests.
final frameMonitorEnabledProvider = Provider<bool>((ref) => kFrameMonitor);

/// The app's frame monitor, attached while the app runs; null when
/// disabled.
final frameMonitorProvider = Provider<FrameMonitor?>((ref) {
  if (!ref.watch(frameMonitorEnabledProvider)) return null;
  final bridge = ref.read(bridgeProvider);
  final monitor = FrameMonitor(
    windowSize: bridge.frameWindowSize(),
    report: bridge.reportFrameTimes,
    onStatus: (status) =>
        ref.read(appearanceProvider.notifier).performanceChanged(status),
  );
  monitor.active = ref.read(appearanceProvider).performance.monitoring;
  ref.listen(
    appearanceProvider.select((a) => a.performance.monitoring),
    (_, monitoring) => monitor.active = monitoring,
  );
  monitor.attach();
  ref.onDispose(monitor.detach);
  return monitor;
});
