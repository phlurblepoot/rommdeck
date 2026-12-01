import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/folder_tile.dart';
import '../widgets/section.dart';
import 'home_page.dart';
import '../theme/rd_icons.dart';

/// The Library tab's root (design 05 §5.3): smart folders above a grid of
/// platform cards.
class PlatformsPage extends ConsumerWidget {
  const PlatformsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final platforms = ref.watch(platformsProvider);
    final shell = ref.read(shellProvider.notifier);
    return NavScope(
      scopeId: const PlatformsRoute().scopeId,
      groups: const {'smart': NavGroupRules(), 'platforms': NavGroupRules()},
      child: platforms.when(
        skipLoadingOnRefresh: true,
        loading: () => const PageLoading(),
        error: (e, _) => PageError(
          error: e,
          onRetry: () => ref.invalidate(platformsProvider),
        ),
        data: (list) {
          final games = list.fold<int>(0, (n, p) => n + p.gameCount);
          final installed = list.fold<int>(0, (n, p) => n + p.installedCount);
          return LayoutBuilder(
            builder: (context, constraints) {
              const pad = RdSpace.xl;
              const gap = RdSpace.lg + 4;
              final width = constraints.maxWidth - pad * 2;
              final columns = (width / 230).floor().clamp(2, 8);
              final cell = (width - gap * (columns - 1)) / columns;
              return CustomScrollView(
                key: const PageStorageKey('library/scroll'),
                slivers: [
                  SliverPadding(
                    padding: const EdgeInsets.fromLTRB(pad, pad, pad, 0),
                    sliver: SliverToBoxAdapter(
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  'Library',
                                  style: context.text.headlineMedium,
                                ),
                                const SizedBox(height: 2),
                                Text(
                                  '$games games on ${list.length} platforms · $installed on this device',
                                  style: context.text.bodyMedium?.copyWith(
                                    color: context.rd.textMuted,
                                  ),
                                ),
                              ],
                            ),
                          ),
                          RdButton(
                            id: 'search',
                            label: 'Search',
                            icon: RdIcons.search,
                            onPressed: shell.openSearch,
                          ),
                        ],
                      ),
                    ),
                  ),
                  SliverPadding(
                    padding: const EdgeInsets.fromLTRB(pad, gap, pad, 0),
                    sliver: SliverToBoxAdapter(
                      child: SizedBox(
                        height: (cell * 0.5).clamp(96.0, 140.0),
                        child: Row(
                          children: [
                            for (final (i, f) in _smartFolders(
                              games,
                              installed,
                            ).indexed) ...[
                              if (i > 0) const SizedBox(width: gap),
                              Expanded(
                                child: FolderTile(
                                  autofocus: i == 0,
                                  navId: 'smart:${f.$1}',
                                  group: 'smart',
                                  title: f.$2,
                                  subtitle: f.$3,
                                  color: f.$4,
                                  icon: f.$5,
                                  onOpen: () => shell.push(f.$6),
                                ),
                              ),
                            ],
                          ],
                        ),
                      ),
                    ),
                  ),
                  const SliverPadding(
                    padding: EdgeInsets.fromLTRB(pad, gap + 8, pad, 0),
                    sliver: SliverToBoxAdapter(
                      child: SectionHeader('Platforms'),
                    ),
                  ),
                  SliverPadding(
                    padding: const EdgeInsets.fromLTRB(pad, 0, pad, pad),
                    sliver: SliverGrid.builder(
                      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                        crossAxisCount: columns,
                        mainAxisSpacing: gap,
                        crossAxisSpacing: gap,
                        childAspectRatio: 1.25,
                      ),
                      itemCount: list.length,
                      itemBuilder: (context, i) {
                        final p = list[i];
                        return FolderTile(
                          navId: 'platform:${p.id}',
                          group: 'platforms',
                          title: p.name,
                          subtitle:
                              '${p.gameCount} games · ${p.installedCount} installed',
                          color: Color(p.color),
                          slug: p.slug,
                          logoPath: p.logoPath,
                          onOpen: () => shell.push(
                            GamesRoute(
                              title: p.name,
                              platformId: p.id,
                              color: Color(p.color),
                            ),
                          ),
                        );
                      },
                    ),
                  ),
                ],
              );
            },
          );
        },
      ),
    );
  }

  static List<(String, String, String, Color, IconData, GamesRoute)>
  _smartFolders(int games, int installed) => [
    (
      'all',
      'All games',
      '$games games',
      kAllGamesColor,
      RdIcons.apps,
      const GamesRoute(title: 'All games', color: kAllGamesColor),
    ),
    (
      'favorites',
      'Favourites',
      'Smart folder',
      kFavoritesColor,
      RdIcons.heart,
      const GamesRoute(
        title: 'Favourites',
        favoritesOnly: true,
        color: kFavoritesColor,
      ),
    ),
    (
      'installed',
      'Installed',
      '$installed on this device',
      kInstalledColor,
      RdIcons.installed,
      const GamesRoute(
        title: 'Installed',
        installedOnly: true,
        color: kInstalledColor,
      ),
    ),
  ];
}
