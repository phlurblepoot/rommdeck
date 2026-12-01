import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../home/home_tiles.dart' show gamesCount;
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../keyboard/keyboard_layout.dart';
import '../library/platform_layouts.dart';
import '../nav/nav_text_field.dart';
import '../nav/nav_widgets.dart';
import '../shell/quick_menu.dart';
import '../shell/shell_state.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/folder_tile.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import 'search_controller.dart';

const _header = 'search-header';
const _recent = 'search-recent';
const _platforms = 'search-platforms';
const _collections = 'search-collections';
const _games = 'search-games';

/// Search (design 05 §5.5): one field, then results grouped into
/// platforms, collections and games, ranked by the core. Y opens it from
/// any page and the Start menu has it too. With a controller the
/// on-screen keyboard opens at once; Done (Start) closes it and focus moves
/// to the results. Filters (platform, installed, favourites) are in the
/// Select quick menu.
class SearchPage extends ConsumerStatefulWidget {
  const SearchPage({super.key, required this.route});

  final SearchRoute route;

  @override
  ConsumerState<SearchPage> createState() => _SearchPageState();
}

class _SearchPageState extends ConsumerState<SearchPage> {
  late final TextEditingController _text;
  final GlobalKey<NavTextFieldState> _field = GlobalKey();
  late final bool _fresh;

  SearchNotifier get _search => ref.read(searchProvider.notifier);

  @override
  void initState() {
    super.initState();
    final state = ref.read(searchProvider);
    _fresh = state.session != widget.route.session;
    _text = TextEditingController(text: _fresh ? '' : state.text);
    // A new search starts empty; providers change after the build.
    if (_fresh) {
      final session = widget.route.session;
      Future.microtask(() {
        if (mounted) _search.begin(session);
      });
    }
  }

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  void _openGame(GameTile tile) {
    unawaited(_search.remember());
    GameActions.of(context).openGame(tile);
  }

  void _open(LibraryEntry entry) {
    unawaited(_search.remember());
    ref.read(shellProvider.notifier).push(entry.route);
  }

  void _searchFor(String text) {
    _text.value = TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(offset: text.length),
    );
    unawaited(_search.searchNow(text));
    unawaited(_search.remember());
  }

  /// Done on the keyboard (or Enter): keep the search, move to the results
  /// once the keyboard has closed (its layer leaves after its animation).
  void _submitted(String _) {
    unawaited(_search.remember());
    unawaited(_focusResults());
  }

  Future<void> _focusResults() async {
    final nav = NavRoot.of(context);
    for (var i = 0; i < 90 && mounted; i++) {
      if (nav.activeLayer?.scopeId == 'search' &&
          !ref.read(searchProvider).loading) {
        break;
      }
      await WidgetsBinding.instance.endOfFrame;
    }
    if (!mounted) return;
    final s = ref.read(searchProvider);
    final first = s.platforms.isNotEmpty
        ? 'search-platform:${s.platforms.first.id}'
        : s.collections.isNotEmpty
        ? 'search-collection:0'
        : s.games.isNotEmpty
        ? 'search-game:${s.games.first.id}'
        : null;
    if (first != null) nav.focusId(first);
  }

  List<QuickMenuSection> _menu(BuildContext context, WidgetRef ref) {
    final s = ref.watch(searchProvider);
    final platforms = ref.watch(platformsProvider).value ?? const [];
    final notifier = ref.read(searchProvider.notifier);
    final f = s.filters;
    final l = context.l10n;
    return [
      QuickMenuSection(l.menuFilter, [
        QuickMenuChoice<int?>(
          id: 'search-platform',
          label: l.searchPlatform,
          icon: RdIcons.library,
          options: [
            QuickMenuOption(null, l.searchAllPlatforms),
            for (final p in platforms) QuickMenuOption(p.id, p.name),
          ],
          selected: f.platformId,
          onSelected: (id) => notifier.setFilters(
            SearchFilters(
              platformId: id,
              installedOnly: f.installedOnly,
              favoritesOnly: f.favoritesOnly,
            ),
          ),
        ),
        QuickMenuToggle(
          id: 'search-installed',
          label: l.filterInstalledOnly,
          icon: RdIcons.installed,
          value: f.installedOnly,
          onChanged: (v) => notifier.setFilters(
            SearchFilters(
              platformId: f.platformId,
              installedOnly: v,
              favoritesOnly: f.favoritesOnly,
            ),
          ),
        ),
        QuickMenuToggle(
          id: 'search-favorites',
          label: l.filterFavouritesOnly,
          icon: RdIcons.heart,
          value: f.favoritesOnly,
          onChanged: (v) => notifier.setFilters(
            SearchFilters(
              platformId: f.platformId,
              installedOnly: f.installedOnly,
              favoritesOnly: v,
            ),
          ),
        ),
        if (s.filtered)
          QuickMenuAction(
            id: 'search-clear-filters',
            label: l.searchClearFilters,
            icon: RdIcons.close,
            onSelected: () => notifier.setFilters(kNoSearchFilters),
          ),
      ]),
      if (s.recent.isNotEmpty)
        QuickMenuSection(l.searchRecent, [
          QuickMenuAction(
            id: 'search-clear-recent',
            label: l.searchClearRecent,
            icon: RdIcons.delete,
            onSelected: () => unawaited(notifier.clearRecent()),
          ),
        ]),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final watched = ref.watch(searchProvider);
    // Until `begin` runs, an earlier search's state is not shown.
    final s = watched.session == widget.route.session
        ? watched
        : const SearchState();
    final c = context.rd;
    final l = context.l10n;
    final width = MediaQuery.sizeOf(context).width;
    final pad = width < 700 ? RdSpace.md : RdSpace.xl;
    final platforms = ref.watch(platformsProvider).value ?? const [];
    final platformName = s.filters.platformId == null
        ? null
        : platforms
              .where((p) => p.id == s.filters.platformId)
              .firstOrNull
              ?.name;

    final header = Padding(
      padding: EdgeInsets.fromLTRB(pad, pad, pad, RdSpace.md),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(l.menuSearch, style: context.text.headlineMedium),
              ),
              RdButton(
                id: 'search-filters',
                group: _header,
                label: s.filtered ? l.searchFiltersOn : l.searchFilters,
                icon: RdIcons.filter,
                kind: s.filtered ? RdButtonKind.primary : RdButtonKind.ghost,
                onPressed: () => openQuickMenu(context, ref),
              ),
            ],
          ),
          const SizedBox(height: RdSpace.md),
          NavTextField(
            key: _field,
            id: 'search-field',
            group: _header,
            controller: _text,
            hint: l.searchHint,
            label: l.menuSearch,
            icon: RdIcons.search,
            autofocus: true,
            editOnStart: _fresh,
            onChanged: _search.setText,
            onSubmitted: _submitted,
            suggestions: () async => [
              for (final r
                  in (await ref.read(bridgeProvider).searchRecent()).take(5))
                OskSuggestion.replace(r),
            ],
          ),
          if (s.filtered || s.searched != null) ...[
            const SizedBox(height: RdSpace.sm),
            Wrap(
              spacing: RdSpace.sm,
              runSpacing: RdSpace.xs,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                if (platformName != null)
                  InfoChip(platformName, icon: RdIcons.library),
                if (s.filters.installedOnly)
                  InfoChip(l.rowInstalled, icon: RdIcons.installed),
                if (s.filters.favoritesOnly)
                  InfoChip(l.smartFavourites, icon: RdIcons.heart),
                if (s.searched != null && s.hasQuery)
                  // Screen readers announce the count as results change.
                  Semantics(
                    liveRegion: true,
                    child: Text(
                      gamesCount(l, s.total),
                      key: const ValueKey('search-count'),
                      style: context.text.bodyMedium?.copyWith(
                        color: c.textMuted,
                      ),
                    ),
                  ),
              ],
            ),
          ],
        ],
      ),
    );

    final slivers = <Widget>[SliverToBoxAdapter(child: header)];
    if (!s.hasQuery) {
      slivers.add(SliverToBoxAdapter(child: _recentList(context, s, pad)));
    } else {
      slivers.addAll(_results(context, s, pad));
    }

    return NavScope(
      scopeId: 'search',
      groups: const {
        _platforms: NavGroupRules.row(),
        _collections: NavGroupRules.row(),
        _recent: NavGroupRules.row(),
      },
      child: ShellHintScope(
        hints: [ShellHint(NavCommand.select, l.searchFilters)],
        child: QuickMenuSource(
          title: l.menuSearch,
          builder: _menu,
          child: NotificationListener<ScrollNotification>(
            onNotification: (n) {
              if (n.metrics.extentAfter < 800) unawaited(_search.loadMore());
              return false;
            },
            child: CustomScrollView(
              key: const PageStorageKey('search/scroll'),
              slivers: slivers,
            ),
          ),
        ),
      ),
    );
  }

  Widget _recentList(BuildContext context, SearchState s, double pad) {
    if (s.recent.isEmpty) {
      return EmptyState(
        icon: RdIcons.search,
        title: context.l10n.searchEmptyTitle,
        message: context.l10n.searchEmptyMessage,
      );
    }
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: pad),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SectionHeader(context.l10n.searchRecent),
          Wrap(
            spacing: RdSpace.sm,
            runSpacing: RdSpace.sm,
            children: [
              for (var i = 0; i < s.recent.length; i++)
                RdButton(
                  id: 'recent:$i',
                  group: _recent,
                  label: s.recent[i],
                  icon: RdIcons.history,
                  onPressed: () => _searchFor(s.recent[i]),
                ),
            ],
          ),
        ],
      ),
    );
  }

  List<Widget> _results(BuildContext context, SearchState s, double pad) {
    final c = context.rd;
    final l = context.l10n;
    final out = <Widget>[];
    final nothing =
        s.searched != null &&
        !s.loading &&
        s.games.isEmpty &&
        s.platforms.isEmpty &&
        s.collections.isEmpty;
    if (s.error != null) {
      out.add(
        SliverToBoxAdapter(
          child: EmptyState(
            icon: RdIcons.error,
            title: l.searchFailed,
            message: describeError(s.error!),
          ),
        ),
      );
      return out;
    }
    if (s.searched == null) {
      out.add(
        const SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.all(RdSpace.xxl),
            child: Center(child: CircularProgressIndicator(strokeWidth: 3)),
          ),
        ),
      );
      return out;
    }
    if (nothing) {
      out.add(
        SliverToBoxAdapter(
          child: EmptyState(
            icon: RdIcons.searchOff,
            title: l.searchNothingMatches(s.searched!),
            message: s.filtered ? l.searchNothingFiltered : l.searchNothingHint,
          ),
        ),
      );
      return out;
    }

    Widget row(String title, String group, List<Widget> tiles) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: EdgeInsets.symmetric(horizontal: pad),
          child: SectionHeader(title, trailing: '${tiles.length}'),
        ),
        SizedBox(
          height: 132,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            clipBehavior: Clip.none,
            padding: EdgeInsets.symmetric(horizontal: pad),
            itemCount: tiles.length,
            separatorBuilder: (_, _) => const SizedBox(width: RdSpace.md),
            itemBuilder: (_, i) => SizedBox(width: 200, child: tiles[i]),
          ),
        ),
        const SizedBox(height: RdSpace.md),
      ],
    );

    if (s.platforms.isNotEmpty) {
      out.add(
        SliverToBoxAdapter(
          child: row(l.libraryPlatforms, _platforms, [
            for (final p in s.platforms)
              Builder(
                builder: (context) {
                  final e = platformEntry(p);
                  return FolderTile(
                    navId: 'search-platform:${p.id}',
                    group: _platforms,
                    title: e.title,
                    subtitle: e.subtitle(l),
                    color: e.color,
                    slug: e.slug,
                    logoPath: e.logoPath,
                    onOpen: () => _open(e),
                  );
                },
              ),
          ]),
        ),
      );
    }
    if (s.collections.isNotEmpty) {
      final entries = folderEntries(
        l,
        c,
        LibraryFolders(smart: const [], collections: s.collections),
      );
      out.add(
        SliverToBoxAdapter(
          child: row(l.homeAddCollections, _collections, [
            for (var i = 0; i < entries.length; i++)
              FolderTile(
                navId: 'search-collection:$i',
                group: _collections,
                title: entries[i].title,
                subtitle: entries[i].subtitle(l),
                color: entries[i].color,
                icon: entries[i].icon,
                coverPaths: entries[i].coverPaths,
                onOpen: () => _open(entries[i]),
              ),
          ]),
        ),
      );
    }
    if (s.games.isEmpty) {
      out.add(
        SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: pad),
            child: StepNote(
              s.filtered
                  ? l.searchNoGamesFiltered(s.searched!)
                  : l.searchNoGames(s.searched!),
            ),
          ),
        ),
      );
    }
    if (s.games.isNotEmpty) {
      final actions = GameActions.of(context);
      out.add(
        SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: pad),
            child: SectionHeader(l.homeAddGames, trailing: '${s.total}'),
          ),
        ),
      );
      out.add(
        SliverPadding(
          padding: EdgeInsets.fromLTRB(pad, 0, pad, pad),
          sliver: SliverGrid(
            gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
              maxCrossAxisExtent: 170,
              mainAxisSpacing: RdSpace.lg,
              crossAxisSpacing: RdSpace.lg,
              childAspectRatio: 0.75,
            ),
            delegate: SliverChildBuilderDelegate((context, i) {
              final tile = s.games[i];
              return GameTileCard(
                key: ValueKey('search-game:${tile.id}'),
                tile: tile,
                navId: 'search-game:${tile.id}',
                group: _games,
                onOpen: () => _openGame(tile),
                onOptions: () => actions.options(tile),
              );
            }, childCount: s.games.length),
          ),
        ),
      );
    }
    return out;
  }
}

/// A quiet line of text in the results.
class StepNote extends StatelessWidget {
  const StepNote(this.text, {super.key});

  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: RdSpace.md),
    child: Row(
      children: [
        RdIconView(RdIcons.searchOff, size: 18, color: context.rd.textMuted),
        const SizedBox(width: RdSpace.sm),
        Expanded(
          child: Text(
            text,
            style: context.text.bodyMedium?.copyWith(
              color: context.rd.textMuted,
            ),
          ),
        ),
      ],
    ),
  );
}
