import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/input.dart';
import '../nav/nav_widgets.dart';
import '../onboarding/onboarding_controller.dart';
import '../pages/onboarding_page.dart';
import '../shell/shell.dart';
import '../sound/ui_sounds.dart';
import '../theme/appearance.dart';
import '../theme/benchmark.dart';
import '../theme/frame_monitor.dart';
import '../theme/frame_times.dart';
import '../theme/theme.dart';

/// The app root: theme, navigation root, keyboard input and the paired gate.
class RommDeckApp extends ConsumerWidget {
  const RommDeckApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Subscribe to the core's event stream once, for the app's lifetime.
    ref.watch(eventRouterProvider);
    // Measure frame times while performance mode is on auto.
    ref.watch(frameMonitorProvider);
    // UI sounds: preferences, theme, navigation and events (05 §5.5).
    ref.watch(uiSoundsProvider);
    final nav = ref.watch(navControllerProvider);
    final appearance = ref.watch(appearanceProvider);
    final forcedReduce = appearance.forcedReduceMotion;
    return MaterialApp(
      onGenerateTitle: (context) => context.l10n.appTitle,
      debugShowCheckedModeBanner: false,
      // Strings (05 §5.10): the language chosen in Settings when RommDeck
      // has it, else the OS's list decides; English is the fallback.
      localizationsDelegates: kLocalizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      locale: supportedLocaleFor(appearance.prefs.language),
      theme: appearance.lightTheme,
      darkTheme: appearance.darkTheme,
      themeMode: appearance.themeMode,
      themeAnimationDuration: Duration(
        milliseconds: appearance.light.motion.mediumMs,
      ),
      builder: (context, child) {
        // Reduce motion follows the OS unless the user chose (05 §5.10);
        // every widget reads it from MediaQuery. So does the text size, up
        // to the largest scale RommDeck lays out for.
        final media = MediaQuery.of(context);
        final override = kTextScaleOverride;
        final textScaler =
            (override == null ? media.textScaler : TextScaler.linear(override))
                .clamp(maxScaleFactor: kMaxTextScale);
        return MediaQuery(
          data: media.copyWith(
            disableAnimations: forcedReduce ?? media.disableAnimations,
            textScaler: textScaler,
          ),
          // The frame-time overlay (09 §9.6 item 12) draws over every page,
          // onboarding included, when it is on.
          child: Stack(
            children: [
              Positioned.fill(
                child: NavRoot(
                  controller: nav,
                  child: NavKeyboardListener(
                    child: child ?? const SizedBox.shrink(),
                  ),
                ),
              ),
              const Positioned.fill(child: FrameTimesOverlay()),
            ],
          ),
        );
      },
      home: const RootGate(),
    );
  }
}

/// Onboarding until the app is paired with a RomM server and the wizard
/// has finished (05 §5.5), then the shell.
/// The first-run benchmark runs over whichever shows first.
class RootGate extends ConsumerWidget {
  const RootGate({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final paired = ref.watch(statusProvider.select((s) => s.paired));
    final onboarding = ref.watch(onboardingProvider.select((s) => s.active));
    return ColoredBox(
      color: context.rd.base,
      child: FirstRunBenchmark(
        child: AnimatedSwitcher(
          duration: context.motion.slow,
          child: paired && !onboarding
              ? const Shell(key: ValueKey('shell'))
              : const OnboardingPage(key: ValueKey('onboarding')),
        ),
      ),
    );
  }
}
