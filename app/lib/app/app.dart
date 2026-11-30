import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';
import '../nav/input.dart';
import '../nav/nav_widgets.dart';
import '../pages/onboarding_page.dart';
import '../shell/shell.dart';
import '../theme/theme.dart';

/// The app root: theme, navigation root, keyboard input and the paired gate.
class RommDeckApp extends ConsumerWidget {
  const RommDeckApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Subscribe to the core's event stream once, for the app's lifetime.
    ref.watch(eventRouterProvider);
    final nav = ref.watch(navControllerProvider);
    return MaterialApp(
      title: 'RommDeck',
      debugShowCheckedModeBanner: false,
      theme: buildTheme(RdColors.light),
      darkTheme: buildTheme(RdColors.dark),
      themeMode: ref.watch(themeModeProvider),
      builder: (context, child) => NavRoot(
        controller: nav,
        child: NavKeyboardListener(child: child ?? const SizedBox.shrink()),
      ),
      home: const RootGate(),
    );
  }
}

/// Onboarding until the app is paired with a RomM server, then the shell.
class RootGate extends ConsumerWidget {
  const RootGate({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final paired = ref.watch(statusProvider.select((s) => s.paired));
    return ColoredBox(
      color: context.rd.base,
      child: AnimatedSwitcher(
        duration: RdMotion.slow,
        child: paired
            ? const Shell(key: ValueKey('shell'))
            : const OnboardingPage(key: ValueKey('onboarding')),
      ),
    );
  }
}
