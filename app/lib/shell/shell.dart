import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../pages/downloads_page.dart';
import '../pages/game_page.dart';
import '../pages/games_page.dart';
import '../pages/home_page.dart';
import '../pages/platforms_page.dart';
import '../pages/settings_page.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/game_actions.dart';
import '../widgets/glass.dart';
import 'background.dart';
import 'bottom_bar.dart';
import 'now_playing.dart';
import 'status_bar.dart';
import 'toasts.dart';

/// The frame every page sits in (design 05 §5.1): status bar, a glass page
/// panel over the crossfading background, and the tab bar with button hints.
class Shell extends ConsumerStatefulWidget {
  const Shell({super.key});

  @override
  ConsumerState<Shell> createState() => _ShellState();
}

class _ShellState extends ConsumerState<Shell> {
  final PageStorageBucket _bucket = PageStorageBucket();
  late final List<OverlayEntry> _pageEntries = [
    OverlayEntry(builder: (_) => const _PageHost(), maintainState: true),
  ];

  bool _onCommand(NavCommand command) {
    final shell = ref.read(shellProvider.notifier);
    switch (command) {
      case NavCommand.back:
        if (shell.pop()) return true;
        if (ref.read(shellProvider).tab != ShellTab.home) {
          shell.selectTab(ShellTab.home);
          return true;
        }
        return false;
      case NavCommand.tabPrev:
        shell.cycleTab(-1);
        return true;
      case NavCommand.tabNext:
        shell.cycleTab(1);
        return true;
      case NavCommand.search:
        shell.openSearch();
        return true;
      case NavCommand.panelLeft:
        shell.selectTab(ShellTab.downloads);
        return true;
      case NavCommand.panelRight:
        _quickSettings();
        return true;
      case NavCommand.start:
        shell.selectTab(ShellTab.settings);
        return true;
      default:
        return false;
    }
  }

  Future<void> _quickSettings() async {
    await showRdDialog<void>(
      context,
      scopeId: 'dialog/quick-settings',
      maxWidth: 440,
      builder: (context, close) => Consumer(
        builder: (context, ref, _) {
          final mode = ref.watch(themeModeProvider);
          return RdDialogBody(
            title: 'Quick settings',
            icon: Icons.tune_rounded,
            content: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('Appearance', style: context.text.titleSmall),
                const SizedBox(height: RdSpace.sm),
                RdSegmented<ThemeMode>(
                  idPrefix: 'theme',
                  options: const [
                    (ThemeMode.light, 'Light', Icons.light_mode_rounded),
                    (ThemeMode.dark, 'Dark', Icons.dark_mode_rounded),
                    (ThemeMode.system, 'System', Icons.brightness_auto_rounded),
                  ],
                  selected: mode,
                  onChanged: ref.read(themeModeProvider.notifier).set,
                ),
              ],
            ),
            actions: [
              RdButton(
                id: 'done',
                label: 'Done',
                kind: RdButtonKind.primary,
                onPressed: close,
              ),
            ],
          );
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    // A conflict found at session end (or by the core in the background while
    // a launch waits) is asked about here.
    ref.listen(conflictPromptProvider, (_, conflict) {
      if (conflict == null) return;
      ref.read(conflictPromptProvider.notifier).clear();
      GameActions.of(context).resolve(conflict);
    });
    final route = ref.watch(shellProvider.select((s) => s.current));
    final heroColor = route is GameRoute
        ? route.color
        : (route is GamesRoute ? route.color : null);
    final width = MediaQuery.sizeOf(context).width;
    final gutter = width < 900 ? RdSpace.md : RdSpace.xl;

    return NavCommandListener(
      onCommand: _onCommand,
      child: Material(
        type: MaterialType.transparency,
        child: Stack(
          fit: StackFit.expand,
          children: [
            ShellBackground(
              overrideColor: route is GameRoute ? heroColor : null,
            ),
            SafeArea(
              child: Column(
                children: [
                  StatusBar(fallbackTitle: _titleOf(route)),
                  Expanded(
                    child: Padding(
                      padding: EdgeInsets.symmetric(horizontal: gutter),
                      child: GlassPanel(
                        radius: RdRadius.xl,
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(RdRadius.xl),
                          child: PageStorage(
                            bucket: _bucket,
                            child: Overlay(
                              initialEntries: _pageEntries,
                              clipBehavior: Clip.hardEdge,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  const BottomBar(),
                ],
              ),
            ),
            const ToastHost(),
            const NowPlayingOverlay(),
          ],
        ),
      ),
    );
  }

  static String? _titleOf(ShellRoute route) => switch (route) {
    HomeRoute() => 'Home',
    PlatformsRoute() => 'Library',
    GamesRoute(:final title) => title,
    GameRoute(:final title) => title,
    DownloadsRoute() => 'Downloads',
    SettingsRoute() => 'Settings',
  };
}

/// Shows the current tab's top page with a shared-axis slide and fade.
class _PageHost extends ConsumerWidget {
  const _PageHost();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(shellProvider);
    final forward = state.forward;
    return AnimatedSwitcher(
      duration: RdMotion.slow,
      switchInCurve: Curves.easeOutCubic,
      switchOutCurve: Curves.easeInCubic,
      layoutBuilder: (current, previous) =>
          Stack(fit: StackFit.expand, children: [...previous, ?current]),
      transitionBuilder: (child, animation) {
        final incoming = child.key == ValueKey(state.pageKey);
        final dx = (forward ? 0.05 : -0.05) * (incoming ? 1 : -1);
        return FadeTransition(
          opacity: animation,
          child: SlideTransition(
            position: Tween(
              begin: Offset(dx, 0),
              end: Offset.zero,
            ).animate(animation),
            child: child,
          ),
        );
      },
      child: KeyedSubtree(
        key: ValueKey(state.pageKey),
        child: _pageFor(state.current),
      ),
    );
  }

  static Widget _pageFor(ShellRoute route) => switch (route) {
    HomeRoute() => const HomePage(),
    PlatformsRoute() => const PlatformsPage(),
    GamesRoute() => GamesPage(route: route),
    GameRoute() => GamePage(route: route),
    DownloadsRoute() => const DownloadsPage(),
    SettingsRoute() => const SettingsPage(),
  };
}
