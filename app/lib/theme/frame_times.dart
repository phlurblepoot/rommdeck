import 'dart:math' as math;
import 'dart:typed_data' show Uint32List;
import 'dart:ui' show FramePhase, FrameTiming;

import 'package:flutter/scheduler.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show Int64List;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../l10n/l10n.dart';
import 'frame_monitor.dart';
import 'tokens.dart';

/// Frame-time measurement for Milestone 2's acceptance numbers (design 09
/// §9.6 item 12; how to read them: `docs/testing/frame-times.md`).
///
/// While it is on (Settings → About → "Show frame times", a long press on
/// the version, or `--dart-define=ROMMDECK_FRAME_TIMES=true`), every frame
/// Flutter times is sent to the core with the page it was drawn on. The
/// core (`rd_theme::frames`) logs a line at info level when a page is left
/// and every 10 s of frames on one, and the overlay shows the page's live
/// numbers. Off, nothing listens: it costs nothing.
///
/// Works in every build mode, but only profile and release builds time
/// frames meaningfully.
const bool kFrameTimesAtStart = bool.fromEnvironment('ROMMDECK_FRAME_TIMES');

/// Whether frame times are measured and shown. Kept for the session only,
/// so a measuring build never stays on by accident.
class FrameTimesSwitch extends Notifier<bool> {
  @override
  bool build() => kFrameTimesAtStart;

  void set(bool on) => state = on;

  void toggle() => state = !state;
}

final frameTimesOnProvider = NotifierProvider<FrameTimesSwitch, bool>(
  FrameTimesSwitch.new,
);

/// When a frame's vsync started, in the engine's clock (microseconds): the
/// same clock as [SchedulerBinding.currentSystemFrameTimeStamp].
int frameVsyncUs(FrameTiming t) =>
    t.timestampInMicroseconds(FramePhase.vsyncStart);

/// Sorts timed frames by the page they were drawn on and sends them to the
/// core; keeps the overlay's numbers.
class FrameTimesMeter {
  FrameTimesMeter({
    required this.record,
    required this.end,
    double Function()? refreshRate,
  }) : refreshRate = refreshRate ?? displayRefreshRate;

  final LiveFrameTimes? Function(PageFrames frames) record;
  final void Function() end;
  final double Function() refreshRate;

  /// The overlay's numbers; null while off or before the first frame.
  final ValueNotifier<LiveFrameTimes?> live = ValueNotifier(null);

  /// The overlay changes at most this often.
  static const overlayEveryUs = 250000;

  /// Pages by the vsync time they appeared at, oldest first.
  final List<(int, String)> _pages = [(0, 'app')];
  bool _on = false;
  bool _attached = false;
  int _shownAtUs = 0;

  bool get on => _on;

  /// The page on screen now.
  String get page => _pages.last.$2;

  set on(bool value) {
    if (value == _on) return;
    _on = value;
    if (value) {
      _attach();
    } else {
      _detach();
      end();
      live.value = null;
    }
  }

  /// [label] is on screen from the frame whose vsync is [sinceUs] on.
  void enterPage(String label, int sinceUs) {
    if (label == page) return;
    _pages.add((sinceUs, label));
    if (_pages.length > 32) _pages.removeRange(0, _pages.length - 32);
  }

  /// The app went to the background: the page's visit ends here.
  void paused() {
    if (_on) end();
  }

  String _pageAt(int vsyncUs) {
    for (var i = _pages.length - 1; i > 0; i--) {
      if (_pages[i].$1 <= vsyncUs) return _pages[i].$2;
    }
    return _pages.first.$2;
  }

  void _attach() {
    if (_attached) return;
    _attached = true;
    SchedulerBinding.instance.addTimingsCallback(addTimings);
  }

  void _detach() {
    if (!_attached) return;
    _attached = false;
    SchedulerBinding.instance.removeTimingsCallback(addTimings);
  }

  void dispose() {
    _detach();
    live.dispose();
  }

  /// Flutter's timings callback; tests call it directly.
  void addTimings(List<FrameTiming> timings) {
    if (!_on || timings.isEmpty) return;
    final hz = refreshRate();
    LiveFrameTimes? latest;
    var start = 0;
    while (start < timings.length) {
      final page = _pageAt(frameVsyncUs(timings[start]));
      var stop = start + 1;
      while (stop < timings.length &&
          _pageAt(frameVsyncUs(timings[stop])) == page) {
        stop++;
      }
      final run = timings.sublist(start, stop);
      latest =
          record(
            PageFrames(
              page: page,
              buildUs: Uint32List.fromList([
                for (final t in run) t.buildDuration.inMicroseconds,
              ]),
              rasterUs: Uint32List.fromList([
                for (final t in run) t.rasterDuration.inMicroseconds,
              ]),
              vsyncUs: Int64List.fromList([
                for (final t in run) frameVsyncUs(t),
              ]),
              refreshHz: hz,
            ),
          ) ??
          latest;
      start = stop;
    }
    // Redrawing the overlay draws a frame too, which comes back here as a
    // batch of one: only more frames than that, a few times a second,
    // change it, so it never keeps itself drawing.
    final at = frameVsyncUs(timings.last);
    if (latest != null &&
        timings.length > 1 &&
        (live.value == null || at - _shownAtUs >= overlayEveryUs)) {
      _shownAtUs = at;
      live.value = latest;
    }
  }
}

final frameTimesMeterProvider = Provider<FrameTimesMeter>((ref) {
  final bridge = ref.read(bridgeProvider);
  final meter = FrameTimesMeter(
    record: bridge.recordPageFrames,
    end: bridge.endPageFrames,
  );
  meter.on = ref.read(frameTimesOnProvider);
  ref.listen(frameTimesOnProvider, (_, on) => meter.on = on);
  final lifecycle = AppLifecycleListener(onHide: meter.paused);
  ref.onDispose(() {
    lifecycle.dispose();
    meter.dispose();
  });
  return meter;
});

/// Tells the meter which page is on screen ([label]: its kind and layout,
/// such as `games/carousel`).
class FramePageLabel extends ConsumerStatefulWidget {
  const FramePageLabel({super.key, required this.label, required this.child});

  final String label;
  final Widget child;

  @override
  ConsumerState<FramePageLabel> createState() => _FramePageLabelState();
}

class _FramePageLabelState extends ConsumerState<FramePageLabel> {
  @override
  void initState() {
    super.initState();
    _report();
  }

  @override
  void didUpdateWidget(FramePageLabel old) {
    super.didUpdateWidget(old);
    if (old.label != widget.label) _report();
  }

  /// From the frame this one finishes: frames before it showed the old page.
  void _report() {
    final label = widget.label;
    final meter = ref.read(frameTimesMeterProvider);
    SchedulerBinding.instance.addPostFrameCallback((_) {
      meter.enterPage(
        label,
        SchedulerBinding.instance.currentSystemFrameTimeStamp.inMicroseconds,
      );
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

String _ms(int us) => (us / 1000).toStringAsFixed(1);

/// The frame-time overlay: the page, its budget, and the 50th and 99th
/// percentile frame times now (the latest 120 frames) and over the visit.
/// Drawn over everything, ignoring input, in its own layer.
class FrameTimesOverlay extends ConsumerWidget {
  const FrameTimesOverlay({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (!ref.watch(frameTimesOnProvider)) return const SizedBox.shrink();
    final meter = ref.watch(frameTimesMeterProvider);
    return IgnorePointer(
      child: SafeArea(
        child: Align(
          alignment: Alignment.bottomLeft,
          child: Padding(
            // Above the bottom bar's hints.
            padding: const EdgeInsets.only(left: RdSpace.sm, bottom: 76),
            child: RepaintBoundary(
              child: ValueListenableBuilder<LiveFrameTimes?>(
                valueListenable: meter.live,
                builder: (context, live, _) => _FrameTimesBox(live: live),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _FrameTimesBox extends StatelessWidget {
  const _FrameTimesBox({required this.live});

  final LiveFrameTimes? live;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final base = context.text.labelSmall?.copyWith(
      color: c.text,
      fontFamily: 'monospace',
      fontFeatures: const [FontFeature.tabularFigures()],
      height: 1.35,
    );
    final live = this.live;
    final l = context.l10n;
    final lines = <InlineSpan>[];
    if (live == null) {
      lines.add(TextSpan(text: l.frameTimesWaiting));
    } else {
      final now = live.now;
      final visit = live.visit;
      Color flag(FrameTimesSummary s) => s.meetsTarget ? c.success : c.danger;
      // The readout is aligned in a monospace font; the indent of the third
      // line follows the first column.
      lines.addAll([
        TextSpan(
          text:
              '${l.frameTimesHeader(live.page, '${live.refreshHz.round()}', _ms(now.budgetUs))}\n',
          style: const TextStyle(fontWeight: FontWeight.w700),
        ),
        TextSpan(
          text:
              '${l.frameTimesNow(_ms(now.p50Us), _ms(now.p99Us), now.frames)}\n',
        ),
        TextSpan(
          text:
              '${l.frameTimesPage(_ms(visit.p50Us), _ms(visit.p99Us), visit.overBudgetPercent.toStringAsFixed(1))}\n',
        ),
        TextSpan(
          text:
              '      ${l.frameTimesDetail(_ms(visit.buildP99Us), _ms(visit.rasterP99Us), _ms(visit.worstUs))}  ',
        ),
        TextSpan(
          text: visit.meetsTarget
              ? l.frameTimesTargetMet
              : l.frameTimesTargetMissed,
          style: TextStyle(color: flag(visit), fontWeight: FontWeight.w700),
        ),
      ]);
    }
    // Above the navigator, outside any page's Material: give the text its
    // own.
    return Semantics(
      label: l.frameTimesLabel,
      child: Material(
        type: MaterialType.transparency,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: c.base.withValues(alpha: 0.9),
            border: Border.all(color: c.divider),
            borderRadius: BorderRadius.circular(context.radii.sm),
          ),
          child: Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: RdSpace.md,
              vertical: RdSpace.sm,
            ),
            child: ConstrainedBox(
              constraints: BoxConstraints(
                maxWidth: math.min(MediaQuery.sizeOf(context).width - 16, 420),
              ),
              child: Text.rich(TextSpan(style: base, children: lines)),
            ),
          ),
        ),
      ),
    );
  }
}
