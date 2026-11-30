import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../widgets/page_states.dart';
import '../theme/tokens.dart';
import '../widgets/cover_art.dart';
import '../widgets/folder_tile.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/section.dart';

/// Smart-folder colours, shared with the Library page.
const kFavoritesColor = RdAccent.coral;
const kInstalledColor = Color(0xFF12B886);
const kAllGamesColor = RdAccent.blue;

/// Home (design 05 §5.2). Milestone 1 uses a fixed first-run layout: a large
/// Continue playing tile, platform folders, recently played and recently
/// added. Edit mode arrives in Milestone 2.
class HomePage extends ConsumerWidget {
  const HomePage({super.key});

  static const _groups = {
    'recent': NavGroupRules(),
    'folders': NavGroupRules(),
    'added': NavGroupRules(),
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final home = ref.watch(homeProvider);
    return NavScope(
      scopeId: const HomeRoute().scopeId,
      groups: _groups,
      child: home.when(
        skipLoadingOnRefresh: true,
        loading: () => const PageLoading(),
        error: (e, _) =>
            PageError(error: e, onRetry: () => ref.invalidate(homeProvider)),
        data: (model) => _HomeBody(model: model),
      ),
    );
  }
}

class _HomeBody extends ConsumerWidget {
  const _HomeBody({required this.model});

  final HomeModel model;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final actions = GameActions.of(context);
    final shell = ref.read(shellProvider.notifier);
    return LayoutBuilder(
      builder: (context, constraints) {
        const pad = RdSpace.xl;
        const gap = RdSpace.lg + 4;
        final width = constraints.maxWidth - pad * 2;
        final wide = width >= 760;
        // Tile size from the width: about 4½ tiles beside the big tile.
        final rightWidth = wide ? width * 0.62 : width;
        const header = 40.0;
        // Tile size: at least ~3½ tiles beside the big tile, and the three
        // rows (two beside it, one below) fill the panel's height when the
        // screen is tall (e.g. the AYN Thor's 1240×1080 bottom screen).
        final fromWidth = (rightWidth - gap * 3) / 3.6;
        final fromHeight =
            (constraints.maxHeight - pad * 2 - 8 - header * 3 - gap * 2) / 3;
        final cell = (wide ? math.min(fromWidth, fromHeight) : fromWidth).clamp(
          112.0,
          220.0,
        );
        final bigHeight = cell * 2 + header * 2 + gap;

        Widget row(
          String group,
          int count,
          Widget Function(int i) item, {
          double? height,
        }) {
          return SizedBox(
            height: height ?? cell,
            child: ListView.separated(
              key: PageStorageKey('home/$group'),
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 10),
              itemCount: count,
              separatorBuilder: (_, _) => const SizedBox(width: gap),
              itemBuilder: (context, i) =>
                  SizedBox(width: height ?? cell, child: item(i)),
            ),
          );
        }

        final folders = _folders(model, shell);
        final recentRow = model.recentlyPlayed.isEmpty
            ? SizedBox(
                height: cell,
                child: const Align(
                  alignment: Alignment.centerLeft,
                  child: EmptyState(
                    icon: Icons.history_rounded,
                    title: 'Nothing played yet',
                  ),
                ),
              )
            : row('recent', model.recentlyPlayed.length, (i) {
                final t = model.recentlyPlayed[i];
                return GameTileCard(
                  tile: t,
                  navId: 'recent:${t.id}',
                  group: 'recent',
                  onOpen: () => actions.openGame(t),
                  onOptions: () => actions.options(t),
                );
              });
        final folderRow = row('folders', folders.length, (i) => folders[i]);

        final topRight = Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const _RowHeader('Recently played'),
            recentRow,
            const SizedBox(height: gap),
            const _RowHeader('Platforms'),
            folderRow,
          ],
        );

        final big = model.continuePlaying == null
            ? _WelcomeTile(onBrowse: () => shell.selectTab(ShellTab.library))
            : _ContinueTile(
                tile: model.continuePlaying!,
                onPlay: () => actions.play(model.continuePlaying!),
                onOptions: () => actions.options(model.continuePlaying!),
              );

        return SingleChildScrollView(
          key: const PageStorageKey('home/scroll'),
          padding: const EdgeInsets.fromLTRB(pad, pad, pad, pad + 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (model.syncProgress != null)
                _SyncBanner(progress: model.syncProgress!),
              if (wide)
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(
                      width: width - rightWidth - gap,
                      height: bigHeight,
                      child: big,
                    ),
                    const SizedBox(width: gap),
                    Expanded(child: topRight),
                  ],
                )
              else ...[
                SizedBox(height: math.min(bigHeight, width * 0.62), child: big),
                const SizedBox(height: gap),
                topRight,
              ],
              const SizedBox(height: gap),
              _RowHeader('Recently added', trailing: 'on RomM'),
              row('added', model.recentlyAdded.length, (i) {
                final t = model.recentlyAdded[i];
                return GameTileCard(
                  tile: t,
                  navId: 'added:${t.id}',
                  group: 'added',
                  onOpen: () => actions.openGame(t),
                  onOptions: () => actions.options(t),
                );
              }),
            ],
          ),
        );
      },
    );
  }

  List<Widget> _folders(HomeModel model, ShellNotifier shell) {
    final platforms = [...model.platforms]
      ..sort((a, b) => b.gameCount.compareTo(a.gameCount));
    return [
      FolderTile(
        navId: 'folder:favorites',
        group: 'folders',
        title: 'Favourites',
        subtitle: 'Smart folder',
        color: kFavoritesColor,
        icon: Icons.favorite_rounded,
        onOpen: () => shell.push(
          const GamesRoute(
            title: 'Favourites',
            favoritesOnly: true,
            color: kFavoritesColor,
          ),
        ),
      ),
      for (final p in platforms)
        FolderTile(
          navId: 'folder:${p.id}',
          group: 'folders',
          title: p.name,
          subtitle: '${p.gameCount} games',
          color: Color(p.color),
          slug: p.slug,
          logoPath: p.logoPath,
          onOpen: () => shell.push(
            GamesRoute(title: p.name, platformId: p.id, color: Color(p.color)),
          ),
        ),
      FolderTile(
        navId: 'folder:installed',
        group: 'folders',
        title: 'Installed',
        subtitle: 'Smart folder',
        color: kInstalledColor,
        icon: Icons.download_done_rounded,
        onOpen: () => shell.push(
          const GamesRoute(
            title: 'Installed',
            installedOnly: true,
            color: kInstalledColor,
          ),
        ),
      ),
    ];
  }
}

class _RowHeader extends StatelessWidget {
  const _RowHeader(this.title, {this.trailing});

  final String title;
  final String? trailing;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 40,
      child: SectionHeader(title, trailing: trailing, padding: EdgeInsets.zero),
    );
  }
}

/// The 2×2 Continue playing tile.
class _ContinueTile extends StatelessWidget {
  const _ContinueTile({
    required this.tile,
    required this.onPlay,
    required this.onOptions,
  });

  final GameTile tile;
  final VoidCallback onPlay;
  final VoidCallback onOptions;

  @override
  Widget build(BuildContext context) {
    final color = Color(tile.color);
    return NavFocusable(
      id: 'continue:${tile.id}',
      label: tile.name,
      color: color,
      confirmLabel: 'Play',
      onConfirm: onPlay,
      onOptions: onOptions,
      autofocus: true,
      focusScale: 1.04,
      radius: RdRadius.xl,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(RdRadius.xl),
        child: LayoutBuilder(
          builder: (context, constraints) {
            final s = constraints.biggest.shortestSide;
            return Stack(
              fit: StackFit.expand,
              children: [
                CoverArt(
                  name: tile.name,
                  color: color,
                  coverPath: tile.coverPath,
                  showTitle: false,
                  showGlyph: false,
                ),
                const DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [Color(0x00000000), Color(0x8C000000)],
                      stops: [0.3, 1],
                    ),
                  ),
                ),
                Positioned(
                  top: 14,
                  right: 14,
                  child: GameBadges(tile: tile, size: 30),
                ),
                Positioned(
                  left: 24,
                  top: 22,
                  child: Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: 6,
                    ),
                    decoration: BoxDecoration(
                      color: Colors.black.withValues(alpha: 0.25),
                      borderRadius: BorderRadius.circular(RdRadius.pill),
                    ),
                    child: const Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          Icons.play_circle_rounded,
                          color: Colors.white,
                          size: 18,
                        ),
                        SizedBox(width: 6),
                        Text(
                          'CONTINUE PLAYING',
                          style: TextStyle(
                            color: Colors.white,
                            fontWeight: FontWeight.w800,
                            fontSize: 12.5,
                            letterSpacing: 1.2,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                Positioned(
                  left: 24,
                  right: 24,
                  bottom: 22,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        tile.name,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          color: Colors.white,
                          fontSize: (s * 0.11).clamp(22.0, 44.0),
                          fontWeight: FontWeight.w900,
                          height: 1.05,
                          letterSpacing: -0.6,
                        ),
                      ),
                      const SizedBox(height: 6),
                      Text(
                        '${tile.platformName}\nLast played ${formatRelative(tile.lastPlayed).toLowerCase()}',
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          color: Colors.white.withValues(alpha: 0.9),
                          fontSize: 15,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      const SizedBox(height: 14),
                      Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 18,
                          vertical: 10,
                        ),
                        decoration: BoxDecoration(
                          color: Colors.white,
                          borderRadius: BorderRadius.circular(RdRadius.pill),
                        ),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Icon(
                              Icons.play_arrow_rounded,
                              color: darken(color, 0.3),
                              size: 22,
                            ),
                            const SizedBox(width: 4),
                            Text(
                              'Play',
                              style: TextStyle(
                                color: darken(color, 0.3),
                                fontWeight: FontWeight.w800,
                                fontSize: 16,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _WelcomeTile extends StatelessWidget {
  const _WelcomeTile({required this.onBrowse});

  final VoidCallback onBrowse;

  @override
  Widget build(BuildContext context) {
    return NavFocusable(
      id: 'welcome',
      label: 'Browse your library',
      confirmLabel: 'Browse',
      onConfirm: onBrowse,
      autofocus: true,
      focusScale: 1.04,
      radius: RdRadius.xl,
      child: Container(
        decoration: BoxDecoration(
          gradient: RdAccent.gradient,
          borderRadius: BorderRadius.circular(RdRadius.xl),
        ),
        padding: const EdgeInsets.all(RdSpace.xl),
        alignment: Alignment.bottomLeft,
        child: const Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(Icons.auto_awesome_rounded, color: Colors.white, size: 36),
            SizedBox(height: 12),
            Text(
              'Pick something to play',
              style: TextStyle(
                color: Colors.white,
                fontSize: 30,
                fontWeight: FontWeight.w900,
                height: 1.1,
              ),
            ),
            SizedBox(height: 6),
            Text(
              'Your RomM library is ready. Games you play show up here.',
              style: TextStyle(
                color: Colors.white,
                fontSize: 15,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SyncBanner extends StatelessWidget {
  const _SyncBanner({required this.progress});

  final SyncProgress progress;

  @override
  Widget build(BuildContext context) {
    final fraction = progress.total == 0 ? 0.0 : progress.done / progress.total;
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.lg),
      child: Row(
        children: [
          const Icon(Icons.sync_rounded, size: 20, color: RdAccent.primary),
          const SizedBox(width: RdSpace.sm),
          Text(progress.label, style: context.text.titleSmall),
          const SizedBox(width: RdSpace.md),
          Expanded(child: ProgressBar(value: fraction, height: 6)),
          const SizedBox(width: RdSpace.md),
          Text(
            '${progress.done} / ${progress.total}',
            style: context.text.bodySmall,
          ),
        ],
      ),
    );
  }
}
