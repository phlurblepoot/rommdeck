import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../theme/appearance.dart';
import '../theme/rd_icons.dart';
import '../theme/tokens.dart';

/// How a games page is laid out (design 05 §5.3).
enum GamesLayout {
  /// Uniform covers; zoom changes the columns.
  grid(RdIcons.grid),

  /// A big focused card with tilt, smaller neighbours, platform pills.
  carousel(RdIcons.carousel),

  /// Horizontal rows: Continue playing, Installed, genres, Recently added.
  rows(RdIcons.rows),

  /// A text list with a details pane.
  list(RdIcons.list);

  const GamesLayout(this.icon);

  final IconData icon;

  String label(AppLocalizations l) => switch (this) {
    GamesLayout.grid => l.layoutGrid,
    GamesLayout.carousel => l.layoutCarousel,
    GamesLayout.rows => l.layoutRows,
    GamesLayout.list => l.layoutList,
  };

  static GamesLayout? parse(String? name) =>
      values.where((l) => l.name == name).firstOrNull;
}

/// How the Library tab's root is laid out.
enum PlatformsLayout {
  /// Platform cards with art, logo and game count.
  grid(RdIcons.grid),

  /// One big card at a time, its art filling the background.
  showcase(RdIcons.carousel),

  /// A vertical list; the focused platform's icon grows beside its stats.
  xmb(RdIcons.list);

  const PlatformsLayout(this.icon);

  final IconData icon;

  String label(AppLocalizations l) => switch (this) {
    PlatformsLayout.grid => l.layoutGrid,
    PlatformsLayout.showcase => l.layoutShowcase,
    PlatformsLayout.xmb => l.layoutList,
  };

  /// The stored name ("xmb" for the list).
  static PlatformsLayout? parse(String? name) =>
      values.where((l) => l.name == name).firstOrNull;
}

/// The page id the Platforms page's layout is remembered under.
const kPlatformsPage = 'platforms';

/// The page kind every games page falls back to.
const kGamesPage = 'games';

/// Where the game grid's zoom is remembered (one for every games page).
const kGridZoomPage = 'games-grid';

/// Where the carousel's disc spin is remembered.
const kCarouselDiscPage = 'games-carousel';

/// The grid's zoom levels: 1 shows the most columns.
const kGridZoomMin = 1;
const kGridZoomMax = 5;
const kGridZoomDefault = 3;

/// The widest a cover is at each grid zoom level, before the columns are
/// worked out from the page's width.
double gridTileWidth(int zoom) => switch (zoom) {
  1 => 120,
  2 => 150,
  3 => 185,
  4 => 230,
  _ => 290,
};

/// The id a games page's layout is remembered under: per platform
/// (`games/platform/2`), per collection, or per smart folder.
String gamesPageId(GamesRoute r) {
  if (r.platformId != null && r.collectionId == null) {
    return '$kGamesPage/platform/${r.platformId}';
  }
  if (r.collectionId != null) {
    return '$kGamesPage/collection/${r.collectionId}';
  }
  const prefix = 'library/games/';
  final tail = r.scopeId.startsWith(prefix)
      ? r.scopeId.substring(prefix.length)
      : r.scopeId;
  return '$kGamesPage/$tail';
}

/// Layout choices made in this session, shown at once while the core stores
/// them (and the tokens reload with them).
class PageLayoutChoices extends Notifier<Map<String, String>> {
  @override
  Map<String, String> build() => const {};

  /// Remembers [layout] on [page]. A games page's choice also becomes the
  /// default of games pages that have no choice of their own, so jumping
  /// between platforms keeps the layout until one was set differently.
  Future<void> choose(String page, String layout) async {
    final kind = page.split('/').first;
    final defaultToo = page.contains('/');
    state = {...state, page: layout, if (defaultToo) kind: layout};
    final bridge = ref.read(bridgeProvider);
    try {
      if (defaultToo) await bridge.setPageLayout(kind, layout);
      if (!ref.mounted) return;
      // Stores it and reloads the preferences, so a later preference change
      // keeps it.
      await ref.read(appearanceProvider.notifier).setPageLayout(page, layout);
    } catch (e) {
      if (ref.mounted) {
        ref
            .read(toastProvider.notifier)
            .showText(
              NoticeLevel.warning,
              (l) => l.errorCouldNotRememberLayout(describeError(e)),
            );
      }
    }
  }
}

final pageLayoutChoicesProvider =
    NotifierProvider<PageLayoutChoices, Map<String, String>>(
      PageLayoutChoices.new,
    );

/// The stored layout name of [page]: this session's choice, else the
/// preferences' (through the tokens), falling back to the page's kind
/// ("games/platform/2" → "games").
String? storedLayout(BuildContext context, WidgetRef ref, String page) {
  final chosen = ref.watch(pageLayoutChoicesProvider);
  final layout = context.tokens.layout;
  final kind = page.split('/').first;
  return chosen[page] ??
      layout.pageLayouts[page] ??
      chosen[kind] ??
      layout.pageLayouts[kind];
}

GamesLayout gamesLayoutOf(BuildContext context, WidgetRef ref, String page) =>
    GamesLayout.parse(storedLayout(context, ref, page)) ?? GamesLayout.grid;

PlatformsLayout platformsLayoutOf(BuildContext context, WidgetRef ref) =>
    PlatformsLayout.parse(storedLayout(context, ref, kPlatformsPage)) ??
    PlatformsLayout.grid;

int gridZoomOf(BuildContext context, WidgetRef ref) {
  final v = storedLayout(context, ref, kGridZoomPage);
  final n = int.tryParse(v?.replaceFirst('zoom-', '') ?? '');
  return (n ?? kGridZoomDefault).clamp(kGridZoomMin, kGridZoomMax);
}

bool discSpinOf(BuildContext context, WidgetRef ref) =>
    storedLayout(context, ref, kCarouselDiscPage) == 'disc-on';

/// How one games page is sorted and filtered (sort and filters come from
/// the Select quick menu). Kept for the session per page.
@immutable
class GamesView {
  const GamesView({
    this.sort = LibrarySort.name,
    this.reverse = false,
    this.installedOnly = false,
    this.favoritesOnly = false,
    this.played,
  });

  final LibrarySort sort;

  /// The sort's opposite direction (Z–A, oldest first).
  final bool reverse;
  final bool installedOnly;
  final bool favoritesOnly;

  /// Only played games (true) or never played ones (false).
  final bool? played;

  GamesView copyWith({
    LibrarySort? sort,
    bool? reverse,
    bool? installedOnly,
    bool? favoritesOnly,
    bool? Function()? played,
  }) => GamesView(
    sort: sort ?? this.sort,
    reverse: reverse ?? this.reverse,
    installedOnly: installedOnly ?? this.installedOnly,
    favoritesOnly: favoritesOnly ?? this.favoritesOnly,
    played: played == null ? this.played : played(),
  );

  /// Filters the user turned on beyond what the page itself is.
  bool get filtered => installedOnly || favoritesOnly || played != null;
}

class GamesViewNotifier extends Notifier<GamesView> {
  GamesViewNotifier(this.route);

  final GamesRoute route;

  @override
  GamesView build() => GamesView(
    sort: route.sort,
    installedOnly: route.installedOnly,
    favoritesOnly: route.favoritesOnly,
    played: route.played,
  );

  void update(GamesView Function(GamesView v) change) => state = change(state);

  /// A new sort field starts in its usual direction.
  void sortBy(LibrarySort sort) =>
      state = state.copyWith(sort: sort, reverse: false);
}

final gamesViewProvider =
    NotifierProvider.family<GamesViewNotifier, GamesView, GamesRoute>(
      GamesViewNotifier.new,
    );

/// The games a page lists.
LibraryQuery queryFor(GamesRoute route, GamesView view) => LibraryQuery(
  platformId: route.platformId,
  collectionId: route.collectionId,
  installedOnly: view.installedOnly,
  favoritesOnly: view.favoritesOnly,
  played: view.played,
  sort: view.sort,
  reverse: view.reverse,
);

String sortLabel(AppLocalizations l, LibrarySort sort) => switch (sort) {
  LibrarySort.name => l.sortName,
  LibrarySort.lastPlayed => l.sortLastPlayed,
  LibrarySort.recentlyAdded => l.sortRecentlyAdded,
  LibrarySort.releaseDate => l.sortReleaseDate,
};

/// The direction a sort runs in, in words.
String directionLabel(
  AppLocalizations l,
  LibrarySort sort, {
  required bool reverse,
}) => switch ((sort, reverse)) {
  (LibrarySort.name, false) => l.sortAToZ,
  (LibrarySort.name, true) => l.sortZToA,
  (LibrarySort.lastPlayed, false) => l.sortMostRecentFirst,
  (LibrarySort.lastPlayed, true) => l.sortLeastRecentFirst,
  (LibrarySort.recentlyAdded, false) => l.sortNewestFirst,
  (LibrarySort.recentlyAdded, true) => l.sortOldestFirst,
  (LibrarySort.releaseDate, false) => l.sortOldestFirst,
  (LibrarySort.releaseDate, true) => l.sortNewestFirst,
};

IconData sortIcon(LibrarySort sort) => switch (sort) {
  LibrarySort.name => RdIcons.sort,
  LibrarySort.lastPlayed => RdIcons.history,
  LibrarySort.recentlyAdded => RdIcons.sparkles,
  LibrarySort.releaseDate => RdIcons.calendar,
};

/// A jump key as the letter indicator shows it: a letter, a year, or a
/// month ("Nov 2026"); games with no value show a dash.
String jumpKeyLabel(AppLocalizations l, LibraryJumpKind kind, String key) {
  if (key.isEmpty) {
    return switch (kind) {
      LibraryJumpKind.month => l.formatNever,
      _ => '–',
    };
  }
  if (kind == LibraryJumpKind.month && key.length >= 7) {
    final month = int.tryParse(key.substring(5, 7));
    final year = int.tryParse(key.substring(0, 4));
    if (month != null && month >= 1 && month <= 12 && year != null) {
      return formatMonth(l, DateTime(year, month));
    }
  }
  return key;
}

/// The row titles of the rows layout.
String rowTitle(AppLocalizations l, LibraryRowKind kind) => switch (kind) {
  LibraryRowKind_ContinuePlaying() => l.rowContinuePlaying,
  LibraryRowKind_Installed() => l.rowInstalled,
  LibraryRowKind_Genre(:final name) => name,
  LibraryRowKind_RecentlyAdded() => l.rowRecentlyAdded,
  LibraryRowKind_All() => l.rowAllGames,
};

/// A stable id per row, for focus memory.
String rowId(LibraryRowKind kind) => switch (kind) {
  LibraryRowKind_ContinuePlaying() => 'continue',
  LibraryRowKind_Installed() => 'installed',
  LibraryRowKind_Genre(:final name) => 'genre-$name',
  LibraryRowKind_RecentlyAdded() => 'added',
  LibraryRowKind_All() => 'all',
};

// ---------- Data ----------

/// The Library page's folders; reloaded when the library changes.
final libraryFoldersProvider = FutureProvider<LibraryFolders>((ref) {
  ref.watch(libraryEpochProvider);
  return ref.watch(bridgeProvider).libraryFolders();
});

/// Where L3/R3 can jump to in a list.
final libraryJumpIndexProvider = FutureProvider.autoDispose
    .family<LibraryJumpIndex, LibraryQuery>((ref, query) {
      ref.watch(libraryEpochProvider);
      return ref.watch(bridgeProvider).libraryJumpIndex(query);
    });

/// The rows layout's rows for a page.
final libraryRowsProvider = FutureProvider.autoDispose
    .family<List<LibraryRow>, LibraryQuery>((ref, query) {
      ref.watch(libraryEpochProvider);
      return ref.watch(bridgeProvider).libraryRows(query);
    });

/// The details pane's summary of a game.
final gameSummaryProvider = FutureProvider.autoDispose.family<GameSummary, int>(
  (ref, gameId) {
    ref.watch(libraryEpochProvider);
    return ref.watch(bridgeProvider).gameSummary(gameId);
  },
);

/// Caps decoded images for the library's covers (05 §5.9): covers are
/// decoded at their drawn size, and at most this many bytes of them stay
/// in memory however far a 30,000-game list scrolls.
const kImageCacheBytes = 96 << 20;
const kImageCacheEntries = 600;

bool _imageCacheSet = false;

/// Applies the cap once.
void ensureLibraryImageCache() {
  if (_imageCacheSet) return;
  _imageCacheSet = true;
  PaintingBinding.instance.imageCache
    ..maximumSize = kImageCacheEntries
    ..maximumSizeBytes = kImageCacheBytes;
}
