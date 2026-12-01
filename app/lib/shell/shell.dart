import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../downloads/free_space_page.dart';
import '../nav/nav_widgets.dart';
import '../pages/downloads_page.dart';
import '../pages/game_page.dart';
import '../pages/games_page.dart';
import '../pages/home_page.dart';
import '../pages/platforms_page.dart';
import '../pages/settings_page.dart';
import '../library/library_view.dart';
import '../search/search_page.dart';
import '../theme/frame_times.dart';
import '../theme/tokens.dart';
import '../widgets/game_actions.dart';
import '../widgets/glass.dart';
import 'background.dart';
import 'bottom_bar.dart';
import 'now_playing.dart';
import 'quick_menu.dart';
import 'shell_panels.dart';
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
      // LT, RT and Start open the Activity panel, Quick Settings and the
      // main menu (05 §5.1); pressed again inside, they close it.
      case NavCommand.panelLeft || NavCommand.panelRight || NavCommand.start:
        openShellPanel(context, panelForCommand(command)!);
        return true;
      // Select: the current page's quick menu (05 §5.3); nothing on a page
      // that has none.
      case NavCommand.select:
        return openQuickMenu(context, ref);
      default:
        return false;
    }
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
            _FrameLabel(route: route),
            ShellBackground(
              overrideColor: route is GameRoute ? heroColor : null,
            ),
            SafeArea(
              child: Column(
                children: [
                  StatusBar(fallbackTitle: _titleOf(context.l10n, route)),
                  Expanded(
                    child: Padding(
                      padding: EdgeInsets.symmetric(horizontal: gutter),
                      child: GlassPanel(
                        radius: context.radii.xl,
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(context.radii.xl),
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

  static String? _titleOf(AppLocalizations l, ShellRoute route) =>
      switch (route) {
        HomeRoute() => l.tabHome,
        PlatformsRoute() => l.tabLibrary,
        GamesRoute(:final title) => title,
        GameRoute(:final title) => title,
        DownloadsRoute() => l.tabDownloads,
        FreeSpaceRoute() => l.freeSpaceTitle,
        SettingsRoute() => l.tabSettings,
        SearchRoute() => l.menuSearch,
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
      duration: context.motion.slow,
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
    FreeSpaceRoute() => const FreeSpacePage(),
    SettingsRoute() => const SettingsPage(),
    SearchRoute() => SearchPage(route: route),
  };
}

/// Names the page on screen for frame-time measurement: its kind and, for
/// library pages, its layout (the acceptance numbers are per layout).
class _FrameLabel extends ConsumerWidget {
  const _FrameLabel({required this.route});

  final ShellRoute route;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final label = switch (route) {
      HomeRoute() => 'home',
      PlatformsRoute() => 'library/${platformsLayoutOf(context, ref).name}',
      final GamesRoute r =>
        'games/${gamesLayoutOf(context, ref, gamesPageId(r)).name}',
      GameRoute() => 'game',
      SearchRoute() => 'search',
      DownloadsRoute() => 'downloads',
      FreeSpaceRoute() => 'downloads/free-space',
      SettingsRoute() => 'settings',
    };
    return FramePageLabel(label: label, child: const SizedBox.shrink());
  }
}
