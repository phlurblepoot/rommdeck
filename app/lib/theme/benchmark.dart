import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../widgets/dialogs.dart';
import '../widgets/glass.dart';
import 'appearance.dart';
import 'frame_monitor.dart';
import 'rd_icons.dart';
import 'tokens.dart';

/// Like the monitor, the benchmark only means something outside debug
/// builds; `--dart-define=ROMMDECK_BENCHMARK=true` forces it.
const bool kBenchmark =
    !kDebugMode || bool.fromEnvironment('ROMMDECK_BENCHMARK');

/// Overridden in tests.
final benchmarkEnabledProvider = Provider<bool>((ref) => kBenchmark);

/// How long the benchmark animates.
const kBenchmarkRun = Duration(seconds: 2);

/// The first-run benchmark (design 05 §5.9): on a fresh install, a short
/// glass-heavy animation runs over the app while its frame times are
/// measured. The core judges them (`rd_theme::perf`) and logs the result.
/// A slow result *suggests* performance mode; the frame monitor is what
/// switches it on by itself. A clear answer is stored, so this runs once.
class FirstRunBenchmark extends ConsumerStatefulWidget {
  const FirstRunBenchmark({super.key, required this.child});

  final Widget child;

  @override
  ConsumerState<FirstRunBenchmark> createState() => _FirstRunBenchmarkState();
}

class _FirstRunBenchmarkState extends ConsumerState<FirstRunBenchmark>
    with SingleTickerProviderStateMixin {
  late final AnimationController _scene = AnimationController(
    vsync: this,
    duration: kBenchmarkRun,
  );
  final List<int> _costs = [];
  bool _running = false;
  bool _collecting = false;

  void _listen(bool on) {
    if (on == _collecting) return;
    _collecting = on;
    if (on) {
      SchedulerBinding.instance.addTimingsCallback(_collect);
    } else {
      SchedulerBinding.instance.removeTimingsCallback(_collect);
    }
  }

  @override
  void initState() {
    super.initState();
    final performance = ref.read(appearanceProvider).performance;
    if (ref.read(benchmarkEnabledProvider) &&
        !performance.benchmarkDone &&
        performance.mode == PerformanceModePref.auto) {
      SchedulerBinding.instance.addPostFrameCallback((_) => _run());
    }
  }

  @override
  void dispose() {
    _listen(false);
    _scene.dispose();
    super.dispose();
  }

  void _collect(List<FrameTiming> timings) {
    for (final t in timings) {
      _costs.add(frameCostUs(t));
    }
  }

  Future<void> _run() async {
    if (!mounted) return;
    setState(() => _running = true);
    _listen(true);
    await _scene.forward(from: 0).orCancel.catchError((_) {});
    // Timings arrive in batches; wait for the last one.
    await Future<void>.delayed(const Duration(milliseconds: 300));
    _listen(false);
    if (!mounted) return;
    setState(() => _running = false);
    final bridge = ref.read(bridgeProvider);
    final appearance = ref.read(appearanceProvider.notifier);
    try {
      final result = await bridge.recordBenchmark(
        FrameSample(
          frameCostsUs: Uint32List.fromList(_costs),
          refreshHz: displayRefreshRate(),
        ),
      );
      await appearance.performanceChanged(await bridge.performanceStatus());
      if (!mounted ||
          result.verdict != BenchmarkVerdict.suggestPerformanceMode) {
        return;
      }
      final yes = await confirmDialog(
        context,
        scopeId: 'dialog/performance-mode',
        title: 'Use performance mode?',
        icon: RdIcons.speed,
        message:
            'Glass effects ran slower than this screen refreshes. '
            'Performance mode draws solid panels instead, so everything '
            'stays smooth. You can change this in Settings, Appearance.',
        cancelLabel: 'Keep glass',
        confirmLabel: 'Use performance mode',
      );
      if (yes) await appearance.setPerformanceMode(PerformanceModePref.on_);
    } catch (e) {
      debugPrint('RommDeck: the benchmark could not be recorded ($e)');
    }
  }

  @override
  Widget build(BuildContext context) {
    return Stack(
      fit: StackFit.expand,
      children: [
        widget.child,
        if (_running) _BenchmarkScene(animation: _scene),
      ],
    );
  }
}

/// Glass cards drifting over a moving wallpaper: the heaviest thing
/// RommDeck draws, for a few seconds. With reduce motion on they only fade.
class _BenchmarkScene extends StatelessWidget {
  const _BenchmarkScene({required this.animation});

  final Animation<double> animation;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final reduce = context.reduceMotion;
    final glows = c.wallpaperGlows.isEmpty
        ? [c.accentColor, c.accentEnd]
        : c.wallpaperGlows;
    return Semantics(
      label: 'Getting RommDeck ready for this screen',
      child: AnimatedBuilder(
        animation: animation,
        builder: (context, _) {
          final t = animation.value;
          // Fade in and out at the ends.
          final fade = math.min(1.0, math.min(t, 1 - t) * 6);
          return Opacity(
            opacity: fade.clamp(0.0, 1.0),
            child: LayoutBuilder(
              builder: (context, constraints) {
                final size = constraints.biggest;
                final card = size.shortestSide * 0.26;
                return Stack(
                  children: [
                    Positioned.fill(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            colors: [c.wallpaperTop, c.wallpaperBottom],
                          ),
                        ),
                      ),
                    ),
                    for (var i = 0; i < glows.length; i++)
                      Positioned.fill(
                        child: DecoratedBox(
                          decoration: BoxDecoration(
                            gradient: RadialGradient(
                              center: Alignment(
                                math.cos(t * math.pi * 2 + i * 2) * 0.7,
                                math.sin(t * math.pi * 2 + i * 2) * 0.7,
                              ),
                              radius: 0.8,
                              colors: [
                                glows[i].withValues(alpha: glows[i].a * 3),
                                glows[i].withValues(alpha: 0),
                              ],
                            ),
                          ),
                        ),
                      ),
                    for (var i = 0; i < 6; i++)
                      Positioned(
                        left:
                            (size.width - card) *
                            (0.5 +
                                0.42 *
                                    math.sin(
                                      (reduce ? 0 : t) * math.pi * 2 + i,
                                    )),
                        top:
                            (size.height - card) *
                            (0.5 +
                                0.38 *
                                    math.cos(
                                      (reduce ? 0 : t) * math.pi * 3 + i * 1.7,
                                    )),
                        width: card,
                        height: card * 0.7,
                        child: Opacity(
                          opacity: reduce
                              ? (0.5 + 0.5 * math.sin(t * math.pi * 4 + i))
                              : 1,
                          child: GlassPanel(child: const SizedBox.expand()),
                        ),
                      ),
                    Center(
                      child: GlassPanel(
                        strong: true,
                        padding: const EdgeInsets.symmetric(
                          horizontal: RdSpace.xl,
                          vertical: RdSpace.lg,
                        ),
                        child: Text(
                          'Getting RommDeck ready for this screen',
                          style: context.text.titleMedium,
                        ),
                      ),
                    ),
                  ],
                );
              },
            ),
          );
        },
      ),
    );
  }
}
