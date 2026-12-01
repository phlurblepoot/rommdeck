import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:intl/intl.dart' show DateFormat;
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/cover_art.dart';
import '../widgets/folder_tile.dart';
import '../widgets/game_tile.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/shrink_to_fit.dart';
import '../widgets/tile_clip.dart';
import '../widgets/word_fit_text.dart';

/// The nav id of a Home tile.
String homeNavId(String tileId) => 'home:$tileId';

/// The nav group of Home's tiles.
const homeGroup = 'home';

String smartFolderName(AppLocalizations l, HomeSmartFolder f) => switch (f) {
  HomeSmartFolder.favorites => l.smartFavourites,
  HomeSmartFolder.continuePlaying => l.rowContinuePlaying,
  HomeSmartFolder.recentlyAdded => l.rowRecentlyAdded,
  HomeSmartFolder.installed => l.rowInstalled,
  HomeSmartFolder.neverPlayed => l.smartNeverPlayed,
};

IconData smartFolderIcon(HomeSmartFolder f) => switch (f) {
  HomeSmartFolder.favorites => RdIcons.heart,
  HomeSmartFolder.continuePlaying => RdIcons.playCircle,
  HomeSmartFolder.recentlyAdded => RdIcons.sparkles,
  HomeSmartFolder.installed => RdIcons.installed,
  HomeSmartFolder.neverPlayed => RdIcons.gamepad,
};

/// Smart folders take their colours from the theme.
Color smartFolderColor(RdColors c, HomeSmartFolder f) => switch (f) {
  HomeSmartFolder.favorites => c.favorite,
  HomeSmartFolder.continuePlaying => c.accentColor,
  HomeSmartFolder.recentlyAdded => c.info,
  HomeSmartFolder.installed => c.success,
  HomeSmartFolder.neverPlayed => c.accentMid,
};

String widgetName(AppLocalizations l, HomeWidgetKind k) => switch (k) {
  HomeWidgetKind.continuePlaying => l.rowContinuePlaying,
  HomeWidgetKind.recentlyPlayed => l.widgetRecentlyPlayed,
  HomeWidgetKind.downloads => l.tabDownloads,
  HomeWidgetKind.syncStatus => l.widgetSyncStatus,
  HomeWidgetKind.clock => l.widgetClock,
  HomeWidgetKind.rommStats => l.widgetRommStats,
};

IconData widgetIcon(HomeWidgetKind k) => switch (k) {
  HomeWidgetKind.continuePlaying => RdIcons.playCircle,
  HomeWidgetKind.recentlyPlayed => RdIcons.history,
  HomeWidgetKind.downloads => RdIcons.download,
  HomeWidgetKind.syncStatus => RdIcons.sync,
  HomeWidgetKind.clock => RdIcons.clock,
  HomeWidgetKind.rommStats => RdIcons.server,
};

/// What a tile is called (status pill, menus, the add picker).
String tileName(AppLocalizations l, HomeTileRef ref, HomeTileContent content) =>
    switch ((ref, content)) {
      (_, HomeTileContent_Game(:final game)) => game.name,
      (HomeTileRef_SmartFolder(:final folder), _) => smartFolderName(l, folder),
      (HomeTileRef_Widget(:final widget), _) => widgetName(l, widget),
      (_, HomeTileContent_Folder(:final folder)) => folder.name ?? l.homeFolder,
      _ => l.homeTile,
    };

String gamesCount(AppLocalizations l, int n) => l.gamesCount(n);

/// The folder colour: the core's (platforms, collections) or the theme's.
Color folderColor(RdColors c, HomeTileRef ref, HomeFolder folder) => switch ((
  folder.color,
  ref,
)) {
  (final int argb, _) => Color(argb),
  (_, HomeTileRef_SmartFolder(:final folder)) => smartFolderColor(c, folder),
  _ => c.accentColor,
};

/// One Home tile: a game or folder through the shared tile widgets, or a
/// widget card. Edit mode marks tiles and lifts the grabbed one.
class HomeTileView extends StatelessWidget {
  const HomeTileView({
    super.key,
    required this.tile,
    required this.onOpen,
    required this.onOptions,
    required this.cellSide,
    this.editing = false,
    this.grabbed = false,
    this.autofocus = false,
  });

  final HomeTile tile;

  /// One grid cell's side: tiles take their corner radius from it (07 §7.2
  /// `tile_corner`), the one-cell radius for bigger tiles too.
  final double cellSide;

  /// A (or a tap). Null when the tile does nothing on its own.
  final VoidCallback? onOpen;

  /// X (or a right-click or long press).
  final VoidCallback onOptions;
  final bool editing;
  final bool grabbed;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final l = context.l10n;
    final radius = context.tokens.layout.tileRadius(cellSide);
    final id = homeNavId(tile.id);
    // In edit mode A picks the tile up, or puts the grabbed one down.
    final confirm = editing
        ? (grabbed ? l.homeEditPutDown : l.homeEditMove)
        : l.hintOpen;
    final Widget child = switch (tile.content) {
      HomeTileContent_Game(:final game) => GameTileCard(
        tile: game,
        navId: id,
        group: homeGroup,
        onOpen: onOpen,
        onOptions: onOptions,
        autofocus: autofocus,
        radius: radius,
        confirmLabel: confirm,
        titleScale: tile.width > 1 ? 1.4 : 1,
      ),
      HomeTileContent_Folder(:final folder) => FolderTile(
        navId: id,
        group: homeGroup,
        title: tileName(l, tile.tile, tile.content),
        subtitle: gamesCount(l, folder.count),
        color: folderColor(c, tile.tile, folder),
        slug: folder.slug,
        logoPath: folder.logoPath,
        icon: switch (tile.tile) {
          HomeTileRef_SmartFolder(:final folder) => smartFolderIcon(folder),
          HomeTileRef_Collection() => RdIcons.library,
          _ => null,
        },
        onOpen: onOpen ?? () {},
        onOptions: onOptions,
        autofocus: autofocus,
        radius: radius,
        confirmLabel: confirm,
      ),
      HomeTileContent_Widget(:final widget) => HomeWidgetCard(
        tile: tile,
        widget: widget,
        onOpen: onOpen,
        onOptions: onOptions,
        autofocus: autofocus,
        editing: editing,
        grabbed: grabbed,
        radius: radius,
      ),
    };
    // Tiles are fixed-size art: their captions grow to 1.5× at most, and
    // the tile's semantics label carries the whole text (05 §5.10).
    final clamped = MediaQuery.withClampedTextScaling(
      maxScaleFactor: kCaptionTextScale,
      child: child,
    );
    if (!editing) return clamped;
    return AnimatedScale(
      scale: grabbed ? 1.06 : 1,
      duration: context.motion.fast,
      child: DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: ShapeDecoration(
          shape: _editOutline(
            context,
            radius,
            BorderSide(
              color: grabbed ? c.accentColor : c.tileBorder,
              width: grabbed ? 3 : 1.5,
            ),
          ),
        ),
        child: clamped,
      ),
    );
  }
}

/// A widget tile (design 05 §5.2): simple cards for now; the theme work
/// styles them.
class HomeWidgetCard extends ConsumerWidget {
  const HomeWidgetCard({
    super.key,
    required this.tile,
    required this.widget,
    required this.onOpen,
    required this.onOptions,
    required this.radius,
    this.autofocus = false,
    this.editing = false,
    this.grabbed = false,
  });

  final HomeTile tile;
  final HomeWidget widget;
  final VoidCallback? onOpen;
  final VoidCallback onOptions;
  final bool autofocus;
  final bool editing;
  final bool grabbed;

  /// The corner radius (the theme's, for one cell).
  final double radius;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final kind = switch (tile.tile) {
      HomeTileRef_Widget(:final widget) => widget,
      _ => HomeWidgetKind.clock,
    };
    final color = switch (widget) {
      HomeWidget_ContinuePlaying(:final game?) => Color(game.color),
      HomeWidget_SyncStatus(:final conflicts) when conflicts > 0 => c.danger,
      HomeWidget_SyncStatus(:final waiting) when waiting > 0 => c.warning,
      HomeWidget_SyncStatus() => c.success,
      HomeWidget_Downloads() => c.accentColor,
      HomeWidget_RecentlyPlayed() => c.accentMid,
      HomeWidget_Clock() => c.accentEnd,
      _ => c.info,
    };
    final outline = tileOutline(context, Size.zero, radius: radius);
    final l = context.l10n;
    final label = switch (widget) {
      HomeWidget_ContinuePlaying(:final game?) => game.name,
      _ => widgetName(l, kind),
    };
    return NavFocusable(
      id: homeNavId(tile.id),
      group: homeGroup,
      label: label,
      semanticLabel: a11yList(l, [
        widgetName(l, kind),
        ..._widgetFacts(l, widget),
      ]),
      color: color,
      confirmLabel: editing
          ? (grabbed ? l.homeEditPutDown : l.homeEditMove)
          : switch (widget) {
              HomeWidget_ContinuePlaying(game: _?) => l.gamePlay,
              _ => l.hintOpen,
            },
      onConfirm: onOpen,
      onOptions: onOptions,
      autofocus: autofocus,
      radius: outline.radius,
      continuous: outline.continuous,
      child: TileClip(
        outline: outline,
        child: switch (widget) {
          HomeWidget_ContinuePlaying(:final game) => _ContinueCard(
            game: game,
            big: tile.height > 1,
          ),
          HomeWidget_RecentlyPlayed(:final games) => _RecentCard(
            games: games,
            color: color,
          ),
          HomeWidget_Downloads(:final active, :final current) => _DownloadsCard(
            active: active,
            current: current,
            color: color,
          ),
          HomeWidget_SyncStatus(
            :final online,
            :final waiting,
            :final conflicts,
          ) =>
            _SyncCard(
              online: online,
              waiting: waiting,
              conflicts: conflicts,
              color: color,
            ),
          HomeWidget_Clock() => _ClockCard(color: color),
          HomeWidget_RommStats(
            :final games,
            :final platforms,
            :final collections,
            :final installed,
            :final serverVersion,
          ) =>
            _StatsCard(
              lines: [
                gamesCount(l, games),
                l.widgetPlatformsCollections(platforms, collections),
                l.libraryOnThisDevice(installed),
              ],
              version: serverVersion,
              color: color,
            ),
        },
      ),
    );
  }
}

/// What a widget card shows, for screen readers.
List<String> _widgetFacts(AppLocalizations l, HomeWidget widget) =>
    switch (widget) {
      HomeWidget_ContinuePlaying(:final game?) => [gameSemanticLabel(l, game)],
      HomeWidget_ContinuePlaying() => [l.widgetPickSomething],
      HomeWidget_RecentlyPlayed(:final games) =>
        games.isEmpty
            ? [l.widgetNothingPlayed]
            : [for (final g in games) g.name],
      HomeWidget_Downloads(:final current) => [
        current?.game.name ?? l.activityNothingDownloading,
      ],
      HomeWidget_SyncStatus(:final online, :final waiting, :final conflicts) =>
        [_syncText(l, online: online, waiting: waiting, conflicts: conflicts)],
      HomeWidget_Clock() => [
        formatClock(l, DateTime.now()),
        DateFormat.EEEE(l.localeName).format(DateTime.now()),
      ],
      HomeWidget_RommStats(
        :final games,
        :final platforms,
        :final collections,
        :final installed,
        :final serverVersion,
      ) =>
        [
          if (serverVersion != null) l.widgetRommVersion(serverVersion),
          gamesCount(l, games),
          l.widgetPlatformsCollections(platforms, collections),
          l.libraryOnThisDevice(installed),
        ],
    };

String _syncText(
  AppLocalizations l, {
  required bool online,
  required int waiting,
  required int conflicts,
}) => conflicts > 0
    ? l.widgetSaveConflicts(conflicts)
    : waiting > 0
    ? l.widgetWaitingToSync(waiting)
    : !online
    ? l.syncStateOffline
    : l.widgetSavesSynced;

/// A coloured card background with a soft gradient.
class _Card extends StatelessWidget {
  const _Card({required this.color, required this.child});

  final Color color;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [lighten(color, 0.18), color, darken(color, 0.25)],
        ),
      ),
      child: LayoutBuilder(
        builder: (context, constraints) => Padding(
          padding: EdgeInsets.all(
            (constraints.biggest.shortestSide * 0.09).clamp(8.0, 22.0),
          ),
          child: child,
        ),
      ),
    );
  }
}

class _CardTitle extends StatelessWidget {
  const _CardTitle(this.icon, this.text);

  final IconData icon;
  final String text;

  @override
  Widget build(BuildContext context) {
    final onArt = context.rd.onArt;
    return Row(
      children: [
        RdIconView(icon, color: onArt, size: 18),
        const SizedBox(width: RdSpace.xs + 2),
        Expanded(
          child: Text(
            text.toUpperCase(),
            semanticsLabel: text,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: context.text.labelMedium?.copyWith(
              color: onArt,
              letterSpacing: 1.1,
            ),
          ),
        ),
      ],
    );
  }
}

class _ContinueCard extends StatelessWidget {
  const _ContinueCard({required this.game, required this.big});

  final GameTile? game;
  final bool big;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final g = game;
    if (g == null) {
      return _Card(
        color: c.accentColor,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _CardTitle(RdIcons.sparkles, context.l10n.rowContinuePlaying),
            Expanded(
              child: ShrinkToFit(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      context.l10n.widgetPickSomething,
                      style: context.text.headlineSmall?.copyWith(
                        color: c.onArt,
                        fontSize:
                            (big ? 26 : 18) * context.tokens.fonts.displayTight,
                        height: 1.1,
                      ),
                    ),
                    const SizedBox(height: RdSpace.xs),
                    Text(
                      context.l10n.widgetGamesShowUpHere,
                      style: context.text.labelLarge?.copyWith(color: c.onArt),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      );
    }
    final color = Color(g.color);
    return LayoutBuilder(
      builder: (context, constraints) {
        final s = constraints.biggest.shortestSide;
        final pad = (s * 0.08).clamp(10.0, 24.0);
        return Stack(
          fit: StackFit.expand,
          children: [
            CoverArt(
              name: g.name,
              color: color,
              coverPath: g.coverPath,
              showTitle: false,
              showGlyph: false,
            ),
            DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [c.artScrim.withValues(alpha: 0), c.artScrim],
                  stops: const [0.25, 1],
                ),
              ),
            ),
            Positioned(
              top: pad * 0.8,
              right: pad * 0.8,
              child: GameBadges(tile: g, size: big ? 30 : 24),
            ),
            Positioned(
              left: pad,
              top: pad,
              right: pad * 4,
              child: _CardTitle(
                RdIcons.playCircle,
                context.l10n.rowContinuePlaying,
              ),
            ),
            Positioned(
              left: pad,
              right: pad,
              bottom: pad,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  WordFitText(
                    g.name,
                    style: context.text.headlineSmall!.copyWith(
                      color: c.onArt,
                      fontSize:
                          (s * (big ? 0.11 : 0.16)).clamp(16.0, 40.0) *
                          context.tokens.fonts.displayTight,
                      height: 1.05,
                    ),
                  ),
                  if (big) ...[
                    const SizedBox(height: RdSpace.xs),
                    Text(
                      context.l10n.widgetPlatformWhen(
                        g.platformName,
                        formatRelative(context.l10n, g.lastPlayed),
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.labelLarge?.copyWith(
                        color: c.onArt.withValues(alpha: 0.9),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ],
        );
      },
    );
  }
}

class _RecentCard extends StatelessWidget {
  const _RecentCard({required this.games, required this.color});

  final List<GameTile> games;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return _Card(
      color: color,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _CardTitle(RdIcons.history, context.l10n.widgetRecentlyPlayed),
          const SizedBox(height: RdSpace.sm),
          Expanded(
            child: games.isEmpty
                ? Align(
                    alignment: Alignment.centerLeft,
                    child: Text(
                      context.l10n.widgetNothingPlayed,
                      style: context.text.labelLarge?.copyWith(color: c.onArt),
                    ),
                  )
                : LayoutBuilder(
                    builder: (context, constraints) {
                      const gap = RdSpace.sm;
                      final h = constraints.maxHeight;
                      final perRow =
                          ((constraints.maxWidth + gap) / (h * 0.8 + gap))
                              .floor()
                              .clamp(1, games.length);
                      return Row(
                        children: [
                          for (var i = 0; i < perRow; i++) ...[
                            if (i > 0) const SizedBox(width: gap),
                            Expanded(
                              child: ClipRRect(
                                borderRadius: BorderRadius.circular(
                                  context.radii.sm,
                                ),
                                child: CoverArt(
                                  name: games[i].name,
                                  color: Color(games[i].color),
                                  coverPath: games[i].coverPath,
                                  platformSlug: games[i].platformSlug,
                                  titleScale: 0.6,
                                ),
                              ),
                            ),
                          ],
                        ],
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }
}

class _DownloadsCard extends ConsumerWidget {
  const _DownloadsCard({
    required this.active,
    required this.current,
    required this.color,
  });

  final int active;
  final DownloadItem? current;
  final Color color;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.rd;
    final d = current;
    final progress = d == null
        ? null
        : progressFor(ref.watch(downloadProgressProvider), d.game);
    return _Card(
      color: color,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _CardTitle(
            RdIcons.download,
            active > 1
                ? context.l10n.widgetDownloadsCount(active)
                : context.l10n.tabDownloads,
          ),
          Expanded(
            child: ShrinkToFit(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    d?.game.name ?? context.l10n.activityNothingDownloading,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.titleMedium?.copyWith(color: c.onArt),
                  ),
                  if (progress != null) ...[
                    const SizedBox(height: RdSpace.sm),
                    ProgressBar(value: progress, height: 6),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _SyncCard extends StatelessWidget {
  const _SyncCard({
    required this.online,
    required this.waiting,
    required this.conflicts,
    required this.color,
  });

  final bool online;
  final int waiting;
  final int conflicts;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final text = _syncText(
      context.l10n,
      online: online,
      waiting: waiting,
      conflicts: conflicts,
    );
    final icon = conflicts > 0
        ? RdIcons.warning
        : waiting > 0
        ? RdIcons.upload
        : !online
        ? RdIcons.cloudOff
        : RdIcons.synced;
    return _Card(
      color: color,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _CardTitle(RdIcons.sync, context.l10n.activitySync),
          Expanded(
            child: ShrinkToFit(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  RdIconView(icon, color: c.onArt, size: 30),
                  const SizedBox(height: RdSpace.xs),
                  Text(
                    text,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.titleSmall?.copyWith(color: c.onArt),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _ClockCard extends StatefulWidget {
  const _ClockCard({required this.color});

  final Color color;

  @override
  State<_ClockCard> createState() => _ClockCardState();
}

class _ClockCardState extends State<_ClockCard> {
  late Timer _timer;
  DateTime _now = DateTime.now();

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(seconds: 15), (_) {
      if (mounted) setState(() => _now = DateTime.now());
    });
  }

  @override
  void dispose() {
    _timer.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return _Card(
      color: widget.color,
      child: FittedBox(
        fit: BoxFit.scaleDown,
        alignment: Alignment.bottomLeft,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              formatClock(context.l10n, _now),
              style: context.text.displaySmall?.copyWith(
                color: c.onArt,
                fontSize: 40 * context.tokens.fonts.displayTight,
                height: 1,
              ),
            ),
            Text(
              DateFormat.EEEE(context.l10n.localeName).format(_now),
              style: context.text.labelLarge?.copyWith(color: c.onArt),
            ),
          ],
        ),
      ),
    );
  }
}

class _StatsCard extends StatelessWidget {
  const _StatsCard({
    required this.lines,
    required this.version,
    required this.color,
  });

  final List<String> lines;
  final String? version;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return _Card(
      color: color,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _CardTitle(
            RdIcons.server,
            version == null
                ? context.l10n.widgetRomm
                : context.l10n.widgetRommVersion(version!),
          ),
          Expanded(
            child: ShrinkToFit(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final l in lines)
                    Text(
                      l,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.labelLarge?.copyWith(color: c.onArt),
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Edit mode's outline around a tile: the tile's own shape.
ShapeBorder _editOutline(BuildContext context, double radius, BorderSide side) {
  final r = BorderRadius.circular(radius);
  return context.tokens.layout.continuousCorners
      ? RoundedSuperellipseBorder(borderRadius: r, side: side)
      : RoundedRectangleBorder(borderRadius: r, side: side);
}
