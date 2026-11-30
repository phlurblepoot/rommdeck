import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The bottom tab bar (design 05 §5.1, proposal P10).
enum ShellTab {
  home('Home', Icons.home_rounded),
  library('Library', Icons.grid_view_rounded),
  downloads('Downloads', Icons.download_rounded),
  settings('Settings', Icons.tune_rounded);

  const ShellTab(this.label, this.icon);

  final String label;
  final IconData icon;
}

/// A page inside the shell frame. Each tab keeps its own stack of these.
@immutable
sealed class ShellRoute {
  const ShellRoute();

  /// Identifies the page for focus memory and scroll restoration.
  String get scopeId;
}

class HomeRoute extends ShellRoute {
  const HomeRoute();

  @override
  String get scopeId => 'home';
}

class PlatformsRoute extends ShellRoute {
  const PlatformsRoute();

  @override
  String get scopeId => 'library';
}

/// A games list: one platform, a smart folder, or search results.
class GamesRoute extends ShellRoute {
  const GamesRoute({
    required this.title,
    this.platformId,
    this.color,
    this.favoritesOnly = false,
    this.installedOnly = false,
    this.search = false,
  });

  const GamesRoute.search() : this(title: 'Search', search: true);

  final String title;
  final int? platformId;
  final Color? color;
  final bool favoritesOnly;
  final bool installedOnly;

  /// Opened from Y: the search field takes focus first.
  final bool search;

  @override
  String get scopeId => search
      ? 'library/search'
      : 'library/games/${platformId ?? 'all'}${favoritesOnly ? '/fav' : ''}${installedOnly ? '/inst' : ''}';

  @override
  bool operator ==(Object other) =>
      other is GamesRoute && other.scopeId == scopeId;

  @override
  int get hashCode => scopeId.hashCode;
}

class GameRoute extends ShellRoute {
  const GameRoute(this.gameId, {required this.title, this.color});

  final int gameId;
  final String title;
  final Color? color;

  @override
  String get scopeId => 'game/$gameId';

  @override
  bool operator ==(Object other) =>
      other is GameRoute && other.gameId == gameId;

  @override
  int get hashCode => gameId.hashCode;
}

class DownloadsRoute extends ShellRoute {
  const DownloadsRoute();

  @override
  String get scopeId => 'downloads';
}

class SettingsRoute extends ShellRoute {
  const SettingsRoute();

  @override
  String get scopeId => 'settings';
}

ShellRoute _rootOf(ShellTab tab) => switch (tab) {
  ShellTab.home => const HomeRoute(),
  ShellTab.library => const PlatformsRoute(),
  ShellTab.downloads => const DownloadsRoute(),
  ShellTab.settings => const SettingsRoute(),
};

@immutable
class ShellState {
  const ShellState({
    required this.tab,
    required this.stacks,
    this.forward = true,
  });

  factory ShellState.initial() => ShellState(
    tab: ShellTab.home,
    stacks: {
      for (final t in ShellTab.values) t: [_rootOf(t)],
    },
  );

  final ShellTab tab;
  final Map<ShellTab, List<ShellRoute>> stacks;

  /// Direction of the last change, for the page transition.
  final bool forward;

  ShellRoute get current => stacks[tab]!.last;
  bool get canPop => stacks[tab]!.length > 1;

  /// A key that changes whenever the visible page does.
  String get pageKey => '${tab.name}:${stacks[tab]!.length}:${current.scopeId}';
}

class ShellNotifier extends Notifier<ShellState> {
  @override
  ShellState build() => ShellState.initial();

  void selectTab(ShellTab tab) {
    if (tab == state.tab) {
      // Selecting the current tab again returns to its root.
      if (state.canPop) _setStack(tab, [_rootOf(tab)], forward: false);
      return;
    }
    state = ShellState(
      tab: tab,
      stacks: state.stacks,
      forward: tab.index > state.tab.index,
    );
  }

  void cycleTab(int delta) {
    final n = ShellTab.values.length;
    final next = ShellTab.values[(state.tab.index + delta + n) % n];
    state = ShellState(tab: next, stacks: state.stacks, forward: delta > 0);
  }

  void push(ShellRoute route) {
    final stack = state.stacks[state.tab]!;
    if (stack.last == route) return;
    _setStack(state.tab, [...stack, route], forward: true);
  }

  /// Pops the current tab's stack. Returns false at a tab's root.
  bool pop() {
    final stack = state.stacks[state.tab]!;
    if (stack.length <= 1) return false;
    _setStack(state.tab, stack.sublist(0, stack.length - 1), forward: false);
    return true;
  }

  /// Search opens from any page (Y).
  void openSearch() {
    final stack = state.stacks[ShellTab.library]!;
    final next = stack.last is GamesRoute && (stack.last as GamesRoute).search
        ? stack
        : [...stack, const GamesRoute.search()];
    state = ShellState(
      tab: ShellTab.library,
      stacks: {...state.stacks, ShellTab.library: next},
      forward: true,
    );
  }

  void reset() => state = ShellState.initial();

  void _setStack(
    ShellTab tab,
    List<ShellRoute> stack, {
    required bool forward,
  }) {
    state = ShellState(
      tab: state.tab,
      stacks: {...state.stacks, tab: stack},
      forward: forward,
    );
  }
}

final shellProvider = NotifierProvider<ShellNotifier, ShellState>(
  ShellNotifier.new,
);
