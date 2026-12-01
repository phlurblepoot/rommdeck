import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/bridge.dart';
import '../theme/rd_icons.dart';

/// The bottom tab bar (design 05 §5.1, proposal P10).
enum ShellTab {
  home('Home', RdIcons.home),
  library('Library', RdIcons.library),
  downloads('Downloads', RdIcons.downloads),
  settings('Settings', RdIcons.settings);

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

/// A games list: one platform, a collection, a smart folder, or search
/// results.
class GamesRoute extends ShellRoute {
  const GamesRoute({
    required this.title,
    this.platformId,
    this.collectionId,
    this.color,
    this.favoritesOnly = false,
    this.installedOnly = false,
    this.played,
    this.sort = LibrarySort.name,
    this.search = false,
  });

  const GamesRoute.search() : this(title: 'Search', search: true);

  /// The Library page a Home folder opens (the core decides its query).
  factory GamesRoute.forQuery(
    LibraryQuery query, {
    required String title,
    Color? color,
  }) => GamesRoute(
    title: title,
    platformId: query.platformId,
    collectionId: query.collectionId,
    color: color,
    favoritesOnly: query.favoritesOnly,
    installedOnly: query.installedOnly,
    played: query.played,
    sort: query.sort,
  );

  final String title;
  final int? platformId;

  /// A RomM collection, as `LibraryQuery.collectionId` takes it.
  final int? collectionId;
  final Color? color;
  final bool favoritesOnly;
  final bool installedOnly;

  /// Only played games (true) or never played ones (false).
  final bool? played;

  /// The order the page starts in.
  final LibrarySort sort;

  /// Opened from Y: the search field takes focus first.
  final bool search;

  @override
  String get scopeId => search
      ? 'library/search'
      : 'library/games/${platformId ?? 'all'}'
            '${collectionId == null ? '' : '/collection$collectionId'}'
            '${favoritesOnly ? '/fav' : ''}${installedOnly ? '/inst' : ''}'
            '${switch (played) {
              true => '/played',
              false => '/unplayed',
              null => '',
            }}'
            '${sort == LibrarySort.name ? '' : '/${sort.name}'}';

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

/// The search page (design 05 §5.5), opened with Y from any page or from
/// the main menu. Each opening is a new [session], so it starts empty.
class SearchRoute extends ShellRoute {
  const SearchRoute({this.session = 0});

  final int session;

  @override
  String get scopeId => 'search';

  @override
  bool operator ==(Object other) =>
      other is SearchRoute && other.session == session;

  @override
  int get hashCode => Object.hash('search', session);
}

class DownloadsRoute extends ShellRoute {
  const DownloadsRoute();

  @override
  String get scopeId => 'downloads';
}

/// "Free up space" (design 05 §5.5), opened from the Downloads page.
class FreeSpaceRoute extends ShellRoute {
  const FreeSpaceRoute();

  @override
  String get scopeId => 'downloads/free-space';

  @override
  bool operator ==(Object other) => other is FreeSpaceRoute;

  @override
  int get hashCode => scopeId.hashCode;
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

  /// Replaces the current page with [route] (the carousel's platform
  /// pills: the next platform takes this one's place, so Back still returns
  /// to the Library).
  void replace(ShellRoute route, {bool forward = true}) {
    final stack = state.stacks[state.tab]!;
    if (stack.last == route) return;
    _setStack(state.tab, [
      ...stack.sublist(0, stack.length - 1),
      route,
    ], forward: forward);
  }

  /// Pops the current tab's stack. Returns false at a tab's root.
  bool pop() {
    final stack = state.stacks[state.tab]!;
    if (stack.length <= 1) return false;
    _setStack(state.tab, stack.sublist(0, stack.length - 1), forward: false);
    return true;
  }

  int _searchSession = 0;

  /// Search opens from any page (Y), on top of the current tab, so Back
  /// returns to where it was opened. On the search page already, nothing
  /// changes.
  void openSearch() {
    if (state.current is SearchRoute) return;
    push(SearchRoute(session: ++_searchSession));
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
