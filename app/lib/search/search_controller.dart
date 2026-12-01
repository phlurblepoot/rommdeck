import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/providers.dart';

/// No filters.
const kNoSearchFilters = SearchFilters(
  installedOnly: false,
  favoritesOnly: false,
);

/// The search page's state (design 05 §5.5). Ranking happens in the core
/// (`rd_library::search`); this keeps what is on screen.
@immutable
class SearchState {
  const SearchState({
    this.session = -1,
    this.text = '',
    this.filters = kNoSearchFilters,
    this.searched,
    this.games = const [],
    this.matches = const [],
    this.platforms = const [],
    this.collections = const [],
    this.total = 0,
    this.loading = false,
    this.error,
    this.recent = const [],
    this.tookMicros,
  });

  /// The [SearchRoute] session this state belongs to.
  final int session;
  final String text;
  final SearchFilters filters;

  /// The text the results are for (null before the first search).
  final String? searched;
  final List<GameTile> games;
  final List<SearchMatch> matches;
  final List<PlatformTile> platforms;
  final List<LibraryFolder> collections;
  final int total;
  final bool loading;
  final Object? error;
  final List<String> recent;
  final int? tookMicros;

  bool get hasQuery => text.trim().isNotEmpty;
  bool get filtered => filters != kNoSearchFilters;
  bool get hasMore => games.length < total;

  SearchState copyWith({
    String? text,
    SearchFilters? filters,
    String? searched,
    List<GameTile>? games,
    List<SearchMatch>? matches,
    List<PlatformTile>? platforms,
    List<LibraryFolder>? collections,
    int? total,
    bool? loading,
    Object? error,
    List<String>? recent,
    int? tookMicros,
  }) => SearchState(
    session: session,
    text: text ?? this.text,
    filters: filters ?? this.filters,
    searched: searched ?? this.searched,
    games: games ?? this.games,
    matches: matches ?? this.matches,
    platforms: platforms ?? this.platforms,
    collections: collections ?? this.collections,
    total: total ?? this.total,
    loading: loading ?? this.loading,
    error: error,
    recent: recent ?? this.recent,
    tookMicros: tookMicros ?? this.tookMicros,
  );
}

/// Debounces typing and asks the core. Results arrive in pages as the grid
/// scrolls; a library change re-runs the search in place.
class SearchNotifier extends Notifier<SearchState> {
  /// Typing pauses this long before the core is asked.
  static const debounce = Duration(milliseconds: 150);
  static const pageSize = 48;

  Timer? _timer;
  int _generation = 0;
  bool _loadingMore = false;

  @override
  SearchState build() {
    ref.onDispose(() => _timer?.cancel());
    ref.listen(libraryEpochProvider, (_, _) {
      if (state.hasQuery) unawaited(_run());
    });
    return const SearchState();
  }

  /// A new search page opened: start empty (a page coming back from a game
  /// keeps its results).
  void begin(int session) {
    if (state.session == session) return;
    _timer?.cancel();
    _generation++;
    state = SearchState(session: session);
    unawaited(loadRecent());
  }

  Future<void> loadRecent() async {
    try {
      final recent = await ref.read(bridgeProvider).searchRecent();
      if (ref.mounted) state = state.copyWith(recent: recent);
    } catch (_) {
      // No suggestions then.
    }
  }

  /// The text changed (each keystroke): search once typing pauses.
  void setText(String text) {
    if (text == state.text) return;
    state = state.copyWith(text: text);
    _timer?.cancel();
    if (text.trim().isEmpty) {
      _generation++;
      state = SearchState(
        session: state.session,
        filters: state.filters,
        recent: state.recent,
      );
      return;
    }
    _timer = Timer(debounce, () => unawaited(_run()));
  }

  /// Search for [text] now (a recent search chosen).
  Future<void> searchNow(String text) async {
    _timer?.cancel();
    state = state.copyWith(text: text);
    await _run();
  }

  void setFilters(SearchFilters filters) {
    if (filters == state.filters) return;
    state = state.copyWith(filters: filters);
    if (state.hasQuery) unawaited(_run());
  }

  Future<void> _run() async {
    final generation = ++_generation;
    final text = state.text;
    final filters = state.filters;
    state = state.copyWith(loading: true);
    try {
      final r = await ref
          .read(bridgeProvider)
          .search(text, filters, limit: pageSize);
      if (!ref.mounted || generation != _generation) return;
      state = state.copyWith(
        searched: text,
        games: r.games,
        matches: r.matches,
        platforms: r.platforms,
        collections: r.collections,
        total: r.total,
        loading: false,
        tookMicros: r.tookMicros.toInt(),
      );
    } catch (e) {
      if (ref.mounted && generation == _generation) {
        state = state.copyWith(loading: false, error: e);
      }
    }
  }

  /// The next page of games, when the grid nears its end.
  Future<void> loadMore() async {
    if (_loadingMore || !state.hasMore || state.searched == null) return;
    _loadingMore = true;
    final generation = _generation;
    try {
      final r = await ref
          .read(bridgeProvider)
          .search(
            state.searched!,
            state.filters,
            offset: state.games.length,
            limit: pageSize,
          );
      if (!ref.mounted || generation != _generation) return;
      state = state.copyWith(
        games: [...state.games, ...r.games],
        matches: [...state.matches, ...r.matches],
        total: r.total,
      );
    } catch (_) {
      // The next scroll asks again.
    } finally {
      _loadingMore = false;
    }
  }

  /// The search was used (a result opened, or Done): keep it in the
  /// recent searches.
  Future<void> remember() async {
    final text = state.text.trim();
    if (text.isEmpty) return;
    try {
      final recent = await ref.read(bridgeProvider).searchRemember(text);
      if (ref.mounted) state = state.copyWith(recent: recent);
    } catch (_) {
      // Not remembered; nothing else changes.
    }
  }

  Future<void> clearRecent() async {
    await ref.read(bridgeProvider).searchClearRecent();
    if (ref.mounted) state = state.copyWith(recent: const []);
  }
}

final searchProvider = NotifierProvider<SearchNotifier, SearchState>(
  SearchNotifier.new,
);
