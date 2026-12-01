import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../home/home_tiles.dart'
    show gamesCount, smartFolderColor, smartFolderName;
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/cover_art.dart';
import '../widgets/folder_tile.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import '../widgets/shrink_to_fit.dart';
import '../widgets/tile_clip.dart';
import 'library_widgets.dart';

/// The nav groups of the Platforms page.
const foldersGroup = 'folders';
const platformsGroup = 'platforms';

/// One thing the Platforms page lists: a folder (All games, a smart folder,
/// a collection) or a platform, with the games page it opens.
@immutable
class LibraryEntry {
  const LibraryEntry({
    required this.key,
    required this.title,
    required this.count,
    required this.color,
    required this.route,
    required this.query,
    this.installed,
    this.icon,
    this.slug,
    this.logoPath,
    this.coverPaths = const [],
    this.description,
  });

  /// Its nav id ("platform:2", "folder:favorites", "collection:4").
  final String key;
  final String title;
  final int count;

  /// Platforms only.
  final int? installed;
  final Color color;
  final IconData? icon;

  /// A platform's slug, for its art.
  final String? slug;
  final String? logoPath;
  final List<String> coverPaths;
  final String? description;
  final GamesRoute route;

  /// The games it holds (for the covers it shows).
  final LibraryQuery query;

  bool get isPlatform => slug != null;

  String subtitle(AppLocalizations l) => installed == null
      ? gamesCount(l, count)
      : l.libraryGamesInstalled(gamesCount(l, count), installed!);
}

IconData smartIcon(HomeSmartFolder f) => switch (f) {
  HomeSmartFolder.favorites => RdIcons.heart,
  HomeSmartFolder.continuePlaying => RdIcons.playCircle,
  HomeSmartFolder.recentlyAdded => RdIcons.sparkles,
  HomeSmartFolder.installed => RdIcons.installed,
  HomeSmartFolder.neverPlayed => RdIcons.gamepad,
};

/// The folders as entries: All games and the smart folders, then the
/// collections.
List<LibraryEntry> folderEntries(
  AppLocalizations l,
  RdColors c,
  LibraryFolders f,
) => [
  for (final folder in [...f.smart, ...f.collections])
    _folderEntry(l, c, folder),
];

LibraryEntry _folderEntry(AppLocalizations l, RdColors c, LibraryFolder f) {
  final (key, title, color, icon) = switch (f.kind) {
    LibraryFolderKind_AllGames() => (
      'folder:all',
      l.rowAllGames,
      c.accentEnd,
      RdIcons.apps,
    ),
    LibraryFolderKind_Smart(:final folder) => (
      'folder:${folder.name}',
      smartFolderName(l, folder),
      smartFolderColor(c, folder),
      smartIcon(folder),
    ),
    LibraryFolderKind_Collection(:final collectionId, :final smart) => (
      '${smart ? 'smart-collection' : 'collection'}:$collectionId',
      f.name ?? l.libraryCollection,
      f.color == null ? c.accentMid : Color(f.color!),
      smart ? RdIcons.sparkles : RdIcons.library,
    ),
  };
  return LibraryEntry(
    key: key,
    title: title,
    count: f.count,
    color: color,
    icon: icon,
    coverPaths: f.coverPaths,
    description: f.description,
    query: f.query,
    route: GamesRoute.forQuery(f.query, title: title, color: color),
  );
}

LibraryEntry platformEntry(PlatformTile p) => LibraryEntry(
  key: 'platform:${p.id}',
  title: p.name,
  count: p.gameCount,
  installed: p.installedCount,
  color: Color(p.color),
  slug: p.slug,
  logoPath: p.logoPath,
  query: LibraryQuery(
    platformId: p.id,
    installedOnly: false,
    favoritesOnly: false,
    sort: LibrarySort.lastPlayed,
    reverse: false,
  ),
  route: GamesRoute(title: p.name, platformId: p.id, color: Color(p.color)),
);

/// What the layouts share: the entries, how to open one, and the focused
/// one (for the showcase background and the list's details).
class PlatformsData {
  const PlatformsData({
    required this.folders,
    required this.platforms,
    required this.open,
    required this.focused,
  });

  final List<LibraryEntry> folders;
  final List<LibraryEntry> platforms;
  final void Function(LibraryEntry e) open;
  final ValueNotifier<LibraryEntry?> focused;
}

/// A folder or platform card, the shared tile in the theme's shape.
class EntryTile extends StatelessWidget {
  const EntryTile({
    super.key,
    required this.entry,
    required this.group,
    required this.onOpen,
    this.focused,
    this.autofocus = false,
  });

  final LibraryEntry entry;
  final String group;
  final VoidCallback onOpen;
  final ValueNotifier<LibraryEntry?>? focused;
  final bool autofocus;

  @override
  Widget build(BuildContext context) => FolderTile(
    navId: entry.key,
    group: group,
    title: entry.title,
    subtitle: entry.subtitle(context.l10n),
    color: entry.color,
    slug: entry.slug,
    logoPath: entry.logoPath,
    icon: entry.icon,
    coverPaths: entry.coverPaths,
    autofocus: autofocus,
    onOpen: onOpen,
    onFocusChange: (on) {
      if (on) focused?.value = entry;
    },
  );
}

// ---------------------------------------------------------------- grid

/// Grid: the folders in a row above a grid of platform cards.
class PlatformsGrid extends StatelessWidget {
  const PlatformsGrid({super.key, required this.data, required this.header});

  final PlatformsData data;
  final Widget header;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        const pad = RdSpace.xl;
        const gap = RdSpace.lg + 4;
        final width = constraints.maxWidth - pad * 2;
        final columns = (width / 230).floor().clamp(2, 8);
        final cell = (width - gap * (columns - 1)) / columns;
        final folderH = (cell * 0.62).clamp(96.0, 150.0);
        return CustomScrollView(
          key: const PageStorageKey('library/grid'),
          slivers: [
            SliverToBoxAdapter(child: header),
            if (data.folders.isNotEmpty) ...[
              SliverPadding(
                padding: const EdgeInsets.fromLTRB(pad, RdSpace.md, pad, 0),
                sliver: SliverToBoxAdapter(
                  child: SectionHeader(context.l10n.libraryFolders),
                ),
              ),
              SliverToBoxAdapter(
                child: SizedBox(
                  height: folderH,
                  child: ListView.separated(
                    key: const PageStorageKey('library/grid/folders'),
                    scrollDirection: Axis.horizontal,
                    padding: const EdgeInsets.symmetric(horizontal: pad),
                    itemCount: data.folders.length,
                    separatorBuilder: (_, _) => const SizedBox(width: gap),
                    itemBuilder: (context, i) => SizedBox(
                      width: folderH * 1.5,
                      child: EntryTile(
                        entry: data.folders[i],
                        group: foldersGroup,
                        focused: data.focused,
                        autofocus: i == 0,
                        onOpen: () => data.open(data.folders[i]),
                      ),
                    ),
                  ),
                ),
              ),
            ],
            SliverPadding(
              padding: const EdgeInsets.fromLTRB(pad, gap + 8, pad, 0),
              sliver: SliverToBoxAdapter(
                child: SectionHeader(context.l10n.libraryPlatforms),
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
                itemCount: data.platforms.length,
                itemBuilder: (context, i) => EntryTile(
                  entry: data.platforms[i],
                  group: platformsGroup,
                  focused: data.focused,
                  autofocus: data.folders.isEmpty && i == 0,
                  onOpen: () => data.open(data.platforms[i]),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

// ---------------------------------------------------------------- showcase

/// Showcase: one big platform card at a time with the platform's art
/// filling the page; the folders sit in a strip above.
class PlatformsShowcase extends ConsumerStatefulWidget {
  const PlatformsShowcase({
    super.key,
    required this.data,
    required this.header,
  });

  final PlatformsData data;
  final Widget header;

  @override
  ConsumerState<PlatformsShowcase> createState() => _PlatformsShowcaseState();
}

class _PlatformsShowcaseState extends ConsumerState<PlatformsShowcase> {
  final ScrollController _scroll = ScrollController();
  double _slot = 1;
  int _index = 0;

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  void _onFocus(int i, LibraryEntry e) {
    _index = i;
    widget.data.focused.value = e;
    scrollToOffset(context, _scroll, i * _slot);
  }

  bool _onScrollEnd(ScrollEndNotification n) {
    if (n.metrics.axis != Axis.horizontal || _slot <= 1) return false;
    final platforms = widget.data.platforms;
    if (platforms.isEmpty) return false;
    final i = (_scroll.offset / _slot).round().clamp(0, platforms.length - 1);
    if (i != _index) {
      NavRoot.of(context).focusId(platforms[i].key, reveal: false);
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final data = widget.data;
    return Stack(
      fit: StackFit.expand,
      children: [
        _EntryBackdrop(focused: data.focused),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            widget.header,
            if (data.folders.isNotEmpty)
              SizedBox(
                height: 60,
                child: ListView.separated(
                  key: const PageStorageKey('library/showcase/folders'),
                  scrollDirection: Axis.horizontal,
                  padding: const EdgeInsets.symmetric(
                    horizontal: RdSpace.xl,
                    vertical: RdSpace.sm,
                  ),
                  itemCount: data.folders.length,
                  separatorBuilder: (_, _) => const SizedBox(width: RdSpace.sm),
                  itemBuilder: (context, i) => _FolderChip(
                    entry: data.folders[i],
                    onOpen: () => data.open(data.folders[i]),
                  ),
                ),
              ),
            Expanded(
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final h = constraints.maxHeight;
                  final w = constraints.maxWidth;
                  final cardH = math.max(140.0, h * 0.84);
                  final cardW = math.min(w * 0.62, cardH * 1.55);
                  final slot = cardW + RdSpace.xl;
                  _slot = slot;
                  return NotificationListener<ScrollEndNotification>(
                    onNotification: _onScrollEnd,
                    child: ListView.builder(
                      key: const PageStorageKey('library/showcase'),
                      controller: _scroll,
                      scrollDirection: Axis.horizontal,
                      physics: SnapPhysics(slot),
                      padding: EdgeInsets.symmetric(
                        horizontal: math.max(0, (w - slot) / 2),
                      ),
                      itemExtent: slot,
                      itemCount: data.platforms.length,
                      itemBuilder: (context, i) {
                        final e = data.platforms[i];
                        return AnimatedBuilder(
                          animation: _scroll,
                          builder: (context, child) {
                            final offset = _scroll.hasClients
                                ? _scroll.offset
                                : _index * slot;
                            final d = ((i * slot - offset) / slot).abs();
                            return Center(
                              child: Opacity(
                                opacity: (1 - 0.45 * math.min(d, 1)).clamp(
                                  0,
                                  1,
                                ),
                                child: Transform.scale(
                                  scale: 1 - 0.12 * math.min(d, 1),
                                  child: child,
                                ),
                              ),
                            );
                          },
                          child: SizedBox(
                            width: cardW,
                            height: cardH,
                            child: _ShowcaseCard(
                              entry: e,
                              // The big card is the page's subject.
                              autofocus: i == 0,
                              onOpen: () => data.open(e),
                              onFocusChange: (on) {
                                if (on) _onFocus(i, e);
                              },
                            ),
                          ),
                        );
                      },
                    ),
                  );
                },
              ),
            ),
            const SizedBox(height: RdSpace.lg),
          ],
        ),
      ],
    );
  }
}

/// A folder as a compact chip (the showcase's strip).
class _FolderChip extends StatelessWidget {
  const _FolderChip({required this.entry, required this.onOpen});

  final LibraryEntry entry;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return NavFocusable(
      id: entry.key,
      group: foldersGroup,
      label: entry.title,
      semanticLabel: a11yList(context.l10n, [
        entry.title,
        entry.subtitle(context.l10n),
      ]),
      color: entry.color,
      confirmLabel: context.l10n.hintOpen,
      onConfirm: onOpen,
      radius: context.radii.pill,
      focusScale: 1.05,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: RdSpace.md),
        decoration: BoxDecoration(
          color: c.glassFillStrong,
          borderRadius: BorderRadius.circular(context.radii.pill),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            RdIconView(entry.icon, size: 18, color: entry.color),
            const SizedBox(width: RdSpace.sm),
            Text(entry.title, style: context.text.labelLarge),
            const SizedBox(width: RdSpace.sm),
            Text(
              '${entry.count}',
              style: context.text.labelMedium?.copyWith(color: c.textMuted),
            ),
          ],
        ),
      ),
    );
  }
}

/// A big platform card: its art, name, counts and a few of its games.
class _ShowcaseCard extends ConsumerWidget {
  const _ShowcaseCard({
    required this.entry,
    required this.onOpen,
    required this.onFocusChange,
    this.autofocus = false,
  });

  final LibraryEntry entry;
  final VoidCallback onOpen;
  final ValueChanged<bool> onFocusChange;
  final bool autofocus;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    return LayoutBuilder(
      builder: (context, constraints) {
        final size = constraints.biggest;
        final outline = tileOutline(
          context,
          Size.square(size.shortestSide * 0.5),
        );
        return NavFocusable(
          id: entry.key,
          group: platformsGroup,
          label: entry.title,
          semanticLabel: a11yList(context.l10n, [
            entry.title,
            entry.subtitle(context.l10n),
          ]),
          color: entry.color,
          confirmLabel: context.l10n.hintOpen,
          onConfirm: onOpen,
          autofocus: autofocus,
          radius: outline.radius,
          continuous: outline.continuous,
          focusScale: 1.03,
          onFocusChange: onFocusChange,
          child: TileClip(
            outline: outline,
            child: Stack(
              fit: StackFit.expand,
              children: [
                PlatformArt(
                  slug: entry.slug ?? '',
                  color: entry.color,
                  logoPath: entry.logoPath,
                ),
                DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [
                        c.artScrim.withValues(alpha: 0),
                        c.artScrim.withValues(alpha: 0.1),
                        c.artScrim,
                      ],
                      stops: const [0, 0.45, 1],
                    ),
                  ),
                ),
                // A few of its games, fanned above the title.
                Positioned(
                  right: size.width * 0.06,
                  top: size.height * 0.1,
                  height: size.height * 0.5,
                  width: size.width * 0.46,
                  child: _CoverFan(query: entry.query),
                ),
                Positioned(
                  left: size.width * 0.06,
                  right: size.width * 0.06,
                  bottom: size.height * 0.07,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        entry.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.displaySmall?.copyWith(
                          color: c.onArt,
                          fontFamily: context.tokens.fonts.display,
                          fontSize:
                              (context.text.displaySmall?.fontSize ?? 36) *
                              context.tokens.fonts.displayTight,
                        ),
                      ),
                      const SizedBox(height: RdSpace.xs),
                      Wrap(
                        spacing: RdSpace.sm,
                        children: [
                          StatChip(
                            gamesCount(context.l10n, entry.count),
                            icon: RdIcons.gamepad,
                            onArt: true,
                          ),
                          if (entry.installed != null)
                            StatChip(
                              context.l10n.libraryInstalledCount(
                                entry.installed!,
                              ),
                              icon: RdIcons.installed,
                              onArt: true,
                            ),
                        ],
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// The first few covers of a list, fanned (latest played first).
class _CoverFan extends ConsumerWidget {
  const _CoverFan({required this.query});

  final LibraryQuery query;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final pager = ref.watch(libraryPagerProvider(query));
    final notifier = pagerOf(ref, query);
    final total = pager.total ?? 0;
    final shown = math.min(total, 4);
    return LayoutBuilder(
      builder: (context, constraints) {
        final h = constraints.maxHeight;
        final w = h * 0.75;
        return Stack(
          clipBehavior: Clip.none,
          children: [
            for (var i = shown - 1; i >= 0; i--)
              Positioned(
                right: i * w * 0.55,
                top: i * h * 0.04,
                width: w,
                height: h,
                child: Transform.rotate(
                  angle: -0.05 * i,
                  child: _FanCover(tile: notifier.itemAt(i)),
                ),
              ),
          ],
        );
      },
    );
  }
}

class _FanCover extends StatelessWidget {
  const _FanCover({required this.tile});

  final GameTile? tile;

  @override
  Widget build(BuildContext context) {
    final t = tile;
    final c = context.rd;
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(context.radii.md),
        boxShadow: [BoxShadow(color: c.shadow, blurRadius: 14)],
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(context.radii.md),
        child: t == null
            ? ColoredBox(color: c.chip)
            : CoverArt(
                name: t.name,
                color: Color(t.color),
                coverPath: t.coverPath,
                titleScale: 0.8,
              ),
      ),
    );
  }
}

/// Behind the showcase: the focused platform's colours, filling the page.
class _EntryBackdrop extends StatelessWidget {
  const _EntryBackdrop({required this.focused});

  final ValueNotifier<LibraryEntry?> focused;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return RepaintBoundary(
      child: ValueListenableBuilder<LibraryEntry?>(
        valueListenable: focused,
        builder: (context, e, _) => AnimatedSwitcher(
          duration: context.motion.hero,
          layoutBuilder: (current, previous) =>
              Stack(fit: StackFit.expand, children: [...previous, ?current]),
          child: e == null
              ? const SizedBox.expand()
              : Stack(
                  key: ValueKey(e.key),
                  fit: StackFit.expand,
                  children: [
                    // The platform's colours, softly, so the header and the
                    // folders stay legible over it.
                    DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: RadialGradient(
                          center: const Alignment(0.2, 0.1),
                          radius: 1.2,
                          colors: [
                            lighten(e.color, 0.15).withValues(alpha: 0.75),
                            e.color.withValues(alpha: 0.5),
                            darken(e.color, 0.3).withValues(alpha: 0.35),
                          ],
                        ),
                      ),
                    ),
                    DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: [
                            c.glassFillStrong.withValues(alpha: 0.35),
                            c.glassFillStrong.withValues(alpha: 0.85),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------- XMB list

/// XMB list: folders and platforms in one vertical list; beside it the
/// focused one's icon, grown large, with a big title and its stats.
class PlatformsXmb extends StatelessWidget {
  const PlatformsXmb({super.key, required this.data, required this.header});

  final PlatformsData data;
  final Widget header;

  /// A row's height.
  static const rowExtent = 64.0;

  @override
  Widget build(BuildContext context) {
    final items = <Object>[
      if (data.folders.isNotEmpty) context.l10n.libraryFolders,
      ...data.folders,
      if (data.platforms.isNotEmpty) context.l10n.libraryPlatforms,
      ...data.platforms,
    ];
    final first = items.whereType<LibraryEntry>().firstOrNull;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        header,
        Expanded(
          child: LayoutBuilder(
            builder: (context, constraints) {
              final listW = math.min(
                460.0,
                math.max(280.0, constraints.maxWidth * 0.4),
              );
              return Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  SizedBox(
                    width: listW,
                    child: ListView.builder(
                      key: const PageStorageKey('library/xmb'),
                      padding: const EdgeInsets.fromLTRB(
                        RdSpace.xl,
                        RdSpace.sm,
                        RdSpace.md,
                        RdSpace.xl,
                      ),
                      itemExtent: rowExtent,
                      itemCount: items.length,
                      itemBuilder: (context, i) => switch (items[i]) {
                        final String title => Align(
                          alignment: Alignment.bottomLeft,
                          child: Padding(
                            padding: const EdgeInsets.only(
                              bottom: RdSpace.sm,
                              left: RdSpace.xs,
                            ),
                            child: Semantics(
                              header: true,
                              child: Text(
                                title.toUpperCase(),
                                semanticsLabel: title,
                                style: context.text.labelMedium?.copyWith(
                                  color: context.rd.textMuted,
                                  letterSpacing: 1.1,
                                ),
                              ),
                            ),
                          ),
                        ),
                        final LibraryEntry e => _XmbRow(
                          entry: e,
                          autofocus: identical(e, first),
                          onOpen: () => data.open(e),
                          onFocus: () => data.focused.value = e,
                        ),
                        _ => const SizedBox.shrink(),
                      },
                    ),
                  ),
                  Expanded(child: _XmbDetails(focused: data.focused)),
                ],
              );
            },
          ),
        ),
      ],
    );
  }
}

class _XmbRow extends StatelessWidget {
  const _XmbRow({
    required this.entry,
    required this.onOpen,
    required this.onFocus,
    this.autofocus = false,
  });

  final LibraryEntry entry;
  final VoidCallback onOpen;
  final VoidCallback onFocus;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: RdSpace.xxs + 1),
      child: NavFocusable(
        id: entry.key,
        group: entry.isPlatform ? platformsGroup : foldersGroup,
        label: entry.title,
        semanticLabel: a11yList(context.l10n, [
          entry.title,
          entry.subtitle(context.l10n),
        ]),
        color: entry.color,
        confirmLabel: context.l10n.hintOpen,
        onConfirm: onOpen,
        autofocus: autofocus,
        radius: context.radii.md,
        focusScale: 1.03,
        onFocusChange: (on) {
          if (on) onFocus();
        },
        child: Container(
          padding: const EdgeInsets.all(RdSpace.xs + 2),
          decoration: BoxDecoration(
            color: c.glassFillStrong.withValues(alpha: 0.6),
            borderRadius: BorderRadius.circular(context.radii.md),
          ),
          child: Row(
            children: [
              AspectRatio(aspectRatio: 1, child: _EntryIcon(entry: entry)),
              const SizedBox(width: RdSpace.md),
              Expanded(
                child: Text(
                  entry.title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.titleMedium,
                ),
              ),
              Text(
                '${entry.count}',
                style: context.text.labelLarge?.copyWith(color: c.textMuted),
              ),
              const SizedBox(width: RdSpace.sm),
            ],
          ),
        ),
      ),
    );
  }
}

/// An entry's square icon: platform art, or its colour and icon.
class _EntryIcon extends StatelessWidget {
  const _EntryIcon({required this.entry});

  final LibraryEntry entry;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final s = constraints.biggest.shortestSide;
        final outline = tileOutline(context, Size.square(s));
        return TileClip(
          outline: outline,
          child: entry.isPlatform
              ? PlatformArt(
                  slug: entry.slug!,
                  color: entry.color,
                  logoPath: entry.logoPath,
                )
              : DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topLeft,
                      end: Alignment.bottomRight,
                      colors: [
                        lighten(entry.color, 0.25),
                        entry.color,
                        darken(entry.color, 0.15),
                      ],
                    ),
                  ),
                  child: Center(
                    child: RdIconView(
                      entry.icon,
                      size: s * 0.5,
                      color: context.rd.onArt,
                    ),
                  ),
                ),
        );
      },
    );
  }
}

/// The focused entry, large: its icon grows in, beside a big title, its
/// stats and a few of its games.
class _XmbDetails extends StatelessWidget {
  const _XmbDetails({required this.focused});

  final ValueNotifier<LibraryEntry?> focused;

  @override
  Widget build(BuildContext context) {
    return ValueListenableBuilder<LibraryEntry?>(
      valueListenable: focused,
      builder: (context, e, _) => AnimatedSwitcher(
        duration: context.motion.medium,
        transitionBuilder: (child, animation) => FadeTransition(
          opacity: animation,
          child: context.reduceMotion
              ? child
              : ScaleTransition(
                  scale: Tween(begin: 0.92, end: 1.0).animate(
                    CurvedAnimation(
                      parent: animation,
                      curve: Curves.easeOutBack,
                    ),
                  ),
                  alignment: Alignment.centerLeft,
                  child: child,
                ),
        ),
        child: e == null
            ? const SizedBox.shrink()
            : _XmbFocused(key: ValueKey(e.key), entry: e),
      ),
    );
  }
}

class _XmbFocused extends StatelessWidget {
  const _XmbFocused({super.key, required this.entry});

  final LibraryEntry entry;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final e = entry;
    return LayoutBuilder(
      builder: (context, constraints) {
        final icon = math.min(220.0, constraints.maxHeight * 0.38);
        return Padding(
          padding: const EdgeInsets.fromLTRB(
            RdSpace.lg,
            RdSpace.lg,
            RdSpace.xl,
            RdSpace.lg,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // On a short screen or with large text the facts shrink to
              // leave the covers room (05 §5.10).
              Flexible(
                flex: 2,
                child: ShrinkToFit(
                  alignment: Alignment.topLeft,
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.center,
                    children: [
                      SizedBox.square(
                        dimension: icon,
                        child: _EntryIcon(entry: e),
                      ),
                      const SizedBox(width: RdSpace.xl),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              e.title,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: context.text.displaySmall?.copyWith(
                                fontFamily: context.tokens.fonts.display,
                                fontSize:
                                    (context.text.displaySmall?.fontSize ??
                                        36) *
                                    context.tokens.fonts.displayTight,
                              ),
                            ),
                            const SizedBox(height: RdSpace.sm),
                            Wrap(
                              spacing: RdSpace.sm,
                              runSpacing: RdSpace.sm,
                              children: [
                                StatChip(
                                  gamesCount(context.l10n, e.count),
                                  icon: RdIcons.gamepad,
                                ),
                                if (e.installed != null)
                                  StatChip(
                                    context.l10n.libraryOnThisDevice(
                                      e.installed!,
                                    ),
                                    icon: RdIcons.installed,
                                  ),
                              ],
                            ),
                            if (e.description != null) ...[
                              const SizedBox(height: RdSpace.sm),
                              Text(
                                e.description!,
                                maxLines: 3,
                                overflow: TextOverflow.ellipsis,
                                style: context.text.bodyMedium?.copyWith(
                                  color: c.textMuted,
                                ),
                              ),
                            ],
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: RdSpace.xl),
              Text(
                e.isPlatform
                    ? context.l10n.libraryPlayedLately
                    : context.l10n.libraryInThisFolder,
                style: context.text.titleSmall?.copyWith(color: c.textMuted),
              ),
              const SizedBox(height: RdSpace.sm),
              Expanded(child: _CoverStrip(query: e.query)),
            ],
          ),
        );
      },
    );
  }
}

/// A row of a list's first covers (not focusable: the list is).
class _CoverStrip extends ConsumerWidget {
  const _CoverStrip({required this.query});

  final LibraryQuery query;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final pager = ref.watch(libraryPagerProvider(query));
    final notifier = pagerOf(ref, query);
    final total = pager.total ?? 0;
    return LayoutBuilder(
      builder: (context, constraints) {
        final h = math.min(constraints.maxHeight, 220.0);
        final w = h * 0.75;
        final n = math.min(
          total,
          (constraints.maxWidth / (w + RdSpace.md)).floor(),
        );
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (var i = 0; i < n; i++)
              Padding(
                padding: const EdgeInsets.only(right: RdSpace.md),
                child: SizedBox(
                  width: w,
                  height: h,
                  child: _FanCover(tile: notifier.itemAt(i)),
                ),
              ),
          ],
        );
      },
    );
  }
}
