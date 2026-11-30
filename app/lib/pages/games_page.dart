import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/section.dart';

enum GamesLayout { grid, list }

/// How one games page is viewed. Remembered per page (design 05 §5.3).
@immutable
class GamesView {
  const GamesView({
    this.layout = GamesLayout.grid,
    this.sort = LibrarySort.name,
    this.installedOnly = false,
    this.favoritesOnly = false,
    this.search = '',
  });

  final GamesLayout layout;
  final LibrarySort sort;
  final bool installedOnly;
  final bool favoritesOnly;
  final String search;

  GamesView copyWith({
    GamesLayout? layout,
    LibrarySort? sort,
    bool? installedOnly,
    bool? favoritesOnly,
    String? search,
  }) => GamesView(
    layout: layout ?? this.layout,
    sort: sort ?? this.sort,
    installedOnly: installedOnly ?? this.installedOnly,
    favoritesOnly: favoritesOnly ?? this.favoritesOnly,
    search: search ?? this.search,
  );
}

class GamesViewNotifier extends Notifier<GamesView> {
  GamesViewNotifier(this.route);

  final GamesRoute route;

  @override
  GamesView build() => GamesView(
    installedOnly: route.installedOnly,
    favoritesOnly: route.favoritesOnly,
  );

  void update(GamesView Function(GamesView v) change) => state = change(state);
}

final gamesViewProvider =
    NotifierProvider.family<GamesViewNotifier, GamesView, GamesRoute>(
      GamesViewNotifier.new,
    );

LibraryQuery queryFor(GamesRoute route, GamesView view) => LibraryQuery(
  platformId: route.platformId,
  search: view.search.trim().isEmpty ? null : view.search.trim(),
  installedOnly: view.installedOnly,
  favoritesOnly: view.favoritesOnly,
  sort: view.sort,
);

String sortLabel(LibrarySort sort) => switch (sort) {
  LibrarySort.name => 'Name',
  LibrarySort.lastPlayed => 'Last played',
  LibrarySort.recentlyAdded => 'Recently added',
  LibrarySort.releaseDate => 'Release date',
};

/// A platform, smart folder or search: grid and list layouts, sort, filters,
/// search, and paging through `libraryPage` as the list scrolls.
class GamesPage extends ConsumerStatefulWidget {
  const GamesPage({super.key, required this.route});

  final GamesRoute route;

  @override
  ConsumerState<GamesPage> createState() => _GamesPageState();
}

class _GamesPageState extends ConsumerState<GamesPage> {
  late final TextEditingController _search = TextEditingController(
    text: ref.read(gamesViewProvider(widget.route)).search,
  );
  final ValueNotifier<GameTile?> _focused = ValueNotifier(null);
  Timer? _debounce;

  @override
  void dispose() {
    _debounce?.cancel();
    _search.dispose();
    _focused.dispose();
    super.dispose();
  }

  void _onSearch(String text) {
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 220), () {
      if (mounted) {
        ref
            .read(gamesViewProvider(widget.route).notifier)
            .update((v) => v.copyWith(search: text));
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final route = widget.route;
    final view = ref.watch(gamesViewProvider(route));
    final viewer = ref.read(gamesViewProvider(route).notifier);
    final query = queryFor(route, view);
    final pager = ref.watch(libraryPagerProvider(query));
    final c = context.rd;
    final total = pager.total;

    final toolbar = Padding(
      padding: const EdgeInsets.fromLTRB(
        RdSpace.xl,
        RdSpace.xl,
        RdSpace.xl,
        RdSpace.md,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              if (route.color != null) ...[
                Container(
                  width: 14,
                  height: 14,
                  decoration: BoxDecoration(
                    color: route.color,
                    shape: BoxShape.circle,
                  ),
                ),
                const SizedBox(width: RdSpace.sm + 2),
              ],
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      route.title,
                      style: context.text.headlineMedium,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    Text(
                      total == null
                          ? 'Loading…'
                          : '$total ${total == 1 ? 'game' : 'games'}',
                      style: context.text.bodyMedium?.copyWith(
                        color: c.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: RdSpace.lg),
              SizedBox(
                width: 320,
                child: NavTextField(
                  id: 'search-field',
                  group: 'toolbar',
                  controller: _search,
                  hint: route.search
                      ? 'Search your library'
                      : 'Search ${route.title}',
                  label: 'Search',
                  icon: Icons.search_rounded,
                  autofocus: route.search,
                  editOnStart: route.search,
                  onChanged: _onSearch,
                  onSubmitted: (text) {
                    _debounce?.cancel();
                    viewer.update((v) => v.copyWith(search: text));
                  },
                ),
              ),
            ],
          ),
          const SizedBox(height: RdSpace.md),
          Wrap(
            spacing: RdSpace.sm + 2,
            runSpacing: RdSpace.sm,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              RdSegmented<GamesLayout>(
                idPrefix: 'layout',
                group: 'toolbar',
                options: const [
                  (GamesLayout.grid, 'Grid', Icons.grid_view_rounded),
                  (GamesLayout.list, 'List', Icons.view_list_rounded),
                ],
                selected: view.layout,
                onChanged: (l) => viewer.update((v) => v.copyWith(layout: l)),
              ),
              RdButton(
                id: 'sort',
                group: 'toolbar',
                label: 'Sort: ${sortLabel(view.sort)}',
                icon: Icons.sort_rounded,
                onPressed: () => viewer.update(
                  (v) => v.copyWith(
                    sort: LibrarySort
                        .values[(v.sort.index + 1) % LibrarySort.values.length],
                  ),
                ),
              ),
              RdToggleChip(
                id: 'installed',
                group: 'toolbar',
                label: 'Installed only',
                icon: Icons.download_done_rounded,
                selected: view.installedOnly,
                onChanged: (on) =>
                    viewer.update((v) => v.copyWith(installedOnly: on)),
              ),
              RdToggleChip(
                id: 'favorites',
                group: 'toolbar',
                label: 'Favourites',
                icon: Icons.favorite_border_rounded,
                selected: view.favoritesOnly,
                onChanged: (on) =>
                    viewer.update((v) => v.copyWith(favoritesOnly: on)),
              ),
            ],
          ),
        ],
      ),
    );

    Widget body;
    if (pager.error != null && pager.items.isEmpty) {
      body = PageError(
        error: pager.error!,
        onRetry: () => ref.invalidate(libraryPagerProvider(query)),
      );
    } else if (total == null) {
      body = const PageLoading();
    } else if (total == 0) {
      body = Center(
        child: EmptyState(
          icon: view.search.isNotEmpty
              ? Icons.search_off_rounded
              : Icons.videogame_asset_off_rounded,
          title: view.search.isNotEmpty
              ? 'No games match "${view.search}"'
              : 'No games here',
          message: view.installedOnly || view.favoritesOnly
              ? 'Try turning off a filter.'
              : null,
        ),
      );
    } else if (view.layout == GamesLayout.grid) {
      body = _GamesGrid(route: route, query: query, total: total);
    } else {
      body = _GamesList(
        route: route,
        query: query,
        total: total,
        focused: _focused,
      );
    }

    return NavScope(
      scopeId: route.scopeId,
      groups: const {'toolbar': NavGroupRules()},
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          toolbar,
          Expanded(
            child: AnimatedSwitcher(
              duration: RdMotion.medium,
              child: KeyedSubtree(key: ValueKey(view.layout), child: body),
            ),
          ),
        ],
      ),
    );
  }
}

class _GamesGrid extends ConsumerWidget {
  const _GamesGrid({
    required this.route,
    required this.query,
    required this.total,
  });

  final GamesRoute route;
  final LibraryQuery query;
  final int total;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.watch(libraryPagerProvider(query));
    final pager = ref.read(libraryPagerProvider(query).notifier);
    final actions = GameActions.of(context);
    return GridView.builder(
      key: PageStorageKey('${route.scopeId}/grid'),
      padding: const EdgeInsets.fromLTRB(
        RdSpace.xl,
        18,
        RdSpace.xl,
        RdSpace.xl,
      ),
      scrollCacheExtent: const ScrollCacheExtent.pixels(600),
      gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
        maxCrossAxisExtent: 200,
        mainAxisSpacing: RdSpace.lg + 6,
        crossAxisSpacing: RdSpace.lg + 6,
        childAspectRatio: 0.75,
      ),
      itemCount: total,
      itemBuilder: (context, i) {
        final tile = pager.itemAt(i);
        if (tile == null) return const _SkeletonTile();
        return GameTileCard(
          tile: tile,
          navId: 'game:${tile.id}',
          autofocus: i == 0 && !route.search,
          onOpen: () => actions.openGame(tile),
          onOptions: () => actions.options(tile),
        );
      },
    );
  }
}

class _SkeletonTile extends StatelessWidget {
  const _SkeletonTile();

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: context.rd.chip,
      borderRadius: BorderRadius.circular(RdRadius.lg),
    ),
  );
}

class _GamesList extends ConsumerWidget {
  const _GamesList({
    required this.route,
    required this.query,
    required this.total,
    required this.focused,
  });

  final GamesRoute route;
  final LibraryQuery query;
  final int total;
  final ValueNotifier<GameTile?> focused;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.watch(libraryPagerProvider(query));
    final pager = ref.read(libraryPagerProvider(query).notifier);
    final actions = GameActions.of(context);
    final list = ListView.builder(
      key: PageStorageKey('${route.scopeId}/list'),
      padding: const EdgeInsets.fromLTRB(
        RdSpace.xl,
        RdSpace.sm,
        RdSpace.xl,
        RdSpace.xl,
      ),
      itemExtent: 84,
      scrollCacheExtent: const ScrollCacheExtent.pixels(600),
      itemCount: total,
      itemBuilder: (context, i) {
        final tile = pager.itemAt(i);
        if (tile == null) {
          return const Padding(
            padding: EdgeInsets.symmetric(vertical: 4),
            child: _SkeletonTile(),
          );
        }
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: _ListRow(
            tile: tile,
            autofocus: i == 0 && !route.search,
            onOpen: () => actions.openGame(tile),
            onOptions: () => actions.options(tile),
            onFocus: () => focused.value = tile,
          ),
        );
      },
    );
    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth < 900) return list;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(flex: 3, child: list),
            Expanded(
              flex: 2,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(
                  0,
                  RdSpace.sm,
                  RdSpace.xl,
                  RdSpace.xl,
                ),
                child: ValueListenableBuilder<GameTile?>(
                  valueListenable: focused,
                  builder: (context, tile, _) =>
                      _DetailsPane(tile: tile ?? pager.itemAt(0)),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _ListRow extends StatelessWidget {
  const _ListRow({
    required this.tile,
    required this.onOpen,
    required this.onOptions,
    required this.onFocus,
    this.autofocus = false,
  });

  final GameTile tile;
  final bool autofocus;
  final VoidCallback onOpen;
  final VoidCallback onOptions;
  final VoidCallback onFocus;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final color = Color(tile.color);
    final status = switch (tile.install) {
      InstallStatus_Installed() => 'Installed',
      InstallStatus_Downloading(:final progress) =>
        'Downloading ${(progress * 100).round()}%',
      InstallStatus_Paused() => 'Paused',
      InstallStatus_Queued() => 'Queued',
      InstallStatus_Failed() => 'Download failed',
      InstallStatus_Missing() => 'Files missing',
      InstallStatus_Orphaned() => 'Removed from RomM',
      InstallStatus_NotInstalled() => 'On RomM',
    };
    return NavFocusable(
      id: 'game:${tile.id}',
      label: tile.name,
      color: color,
      confirmLabel: 'Open',
      onConfirm: onOpen,
      onOptions: onOptions,
      autofocus: autofocus,
      focusScale: 1.025,
      radius: RdRadius.md,
      onFocusChange: (f) {
        if (f) onFocus();
      },
      child: Container(
        padding: const EdgeInsets.all(RdSpace.sm),
        decoration: BoxDecoration(
          color: c.glassFillStrong.withValues(alpha: 0.55),
          borderRadius: BorderRadius.circular(RdRadius.md),
        ),
        child: Row(
          children: [
            AspectRatio(
              aspectRatio: 1,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(RdRadius.sm),
                child: CoverArt(
                  name: tile.name,
                  color: color,
                  coverPath: tile.coverPath,
                  showTitle: false,
                ),
              ),
            ),
            const SizedBox(width: RdSpace.md),
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    tile.name,
                    style: context.text.titleMedium,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 2),
                  Text(
                    '${tile.platformName} · $status',
                    style: context.text.bodySmall,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ],
              ),
            ),
            if (tile.favorite)
              const Icon(
                Icons.favorite_rounded,
                color: RdAccent.coral,
                size: 20,
              ),
            const SizedBox(width: RdSpace.md),
            SizedBox(
              width: 110,
              child: Text(
                tile.lastPlayed == null ? '' : formatRelative(tile.lastPlayed),
                textAlign: TextAlign.right,
                style: context.text.bodySmall,
              ),
            ),
            const SizedBox(width: RdSpace.sm),
          ],
        ),
      ),
    );
  }
}

class _DetailsPane extends ConsumerWidget {
  const _DetailsPane({required this.tile});

  final GameTile? tile;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = tile;
    if (t == null) return const SizedBox.shrink();
    final c = context.rd;
    final detail = ref.watch(gameDetailProvider(t.id)).value;
    final save = detail?.saves.isNotEmpty == true ? detail!.saves.first : null;
    return Container(
      padding: const EdgeInsets.all(RdSpace.xl),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(RdRadius.lg),
      ),
      child: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            AspectRatio(
              aspectRatio: 16 / 9,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(RdRadius.md),
                child: CoverArt(
                  name: t.name,
                  color: Color(t.color),
                  coverPath: t.coverPath,
                  platformSlug: t.platformSlug,
                ),
              ),
            ),
            const SizedBox(height: RdSpace.lg),
            Text(t.name, style: context.text.headlineSmall),
            Text(
              [
                t.platformName,
                if (detail?.releaseYear != null) '${detail!.releaseYear}',
              ].join(' · '),
              style: context.text.bodyMedium?.copyWith(color: c.textMuted),
            ),
            const SizedBox(height: RdSpace.md),
            Wrap(
              spacing: RdSpace.sm,
              runSpacing: RdSpace.sm,
              children: [
                InfoChip(
                  formatPlaytime(detail?.playtimeMinutes),
                  icon: Icons.timer_outlined,
                ),
                if (save != null)
                  InfoChip(
                    _saveLabel(save.status),
                    icon: Icons.save_rounded,
                    color: _saveColor(c, save.status),
                  ),
                if (t.favorite)
                  const InfoChip(
                    'Favourite',
                    icon: Icons.favorite_rounded,
                    color: RdAccent.coral,
                  ),
              ],
            ),
            if (detail?.summary != null) ...[
              const SizedBox(height: RdSpace.md),
              Text(
                detail!.summary!,
                style: context.text.bodyMedium?.copyWith(color: c.textMuted),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

String _saveLabel(SyncBadge b) => switch (b) {
  SyncBadge.synced => 'Save synced',
  SyncBadge.pending => 'Sync waiting',
  SyncBadge.conflict => 'Save conflict',
  SyncBadge.offline => 'Offline',
  SyncBadge.none => 'No save',
};

Color? _saveColor(RdColors c, SyncBadge b) => switch (b) {
  SyncBadge.synced => c.success,
  SyncBadge.pending => c.warning,
  SyncBadge.conflict => c.danger,
  _ => null,
};

/// Exposed for the game page.
String saveStatusLabel(SyncBadge b) => _saveLabel(b);
Color? saveStatusColor(RdColors c, SyncBadge b) => _saveColor(c, b);
