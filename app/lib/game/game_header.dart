import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../library/library_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/cover_art.dart';
import '../widgets/game_actions.dart';
import '../widgets/game_tile.dart';
import '../widgets/rd_icon_view.dart';

/// The game page's header (design 05 §5.4): the hero art crossfading in
/// behind, the cover, the platform, the title, the year, play time on this
/// device and RomM's total, the save status, then the primary action, the
/// favourite and the options menu.
///
/// RomM's mirror has no per-game logo, so the title is drawn as text in
/// the theme's display font.
class GameHeader extends ConsumerWidget {
  const GameHeader({
    super.key,
    required this.detail,
    required this.facts,
    required this.coverKey,
    required this.onPlay,
    required this.onOptions,
  });

  final GameDetail detail;

  /// Null while loading (or when the core could not read them).
  final GameFacts? facts;

  /// The cover's key: the launch animation grows from its rectangle.
  final GlobalKey coverKey;
  final VoidCallback onPlay;
  final VoidCallback onOptions;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tile = detail.tile;
    final color = Color(tile.color);
    final actions = GameActions.of(context);
    final live = ref.watch(downloadProgressProvider);
    final progress = progressFor(live, tile);
    final primary = primaryActionFor(tile.install);
    final c = context.rd;
    final l = context.l10n;

    final Widget primaryButton = switch (primary) {
      PrimaryAction.play => RdButton(
        id: 'play',
        group: 'actions',
        label: l.gamePlay,
        icon: RdIcons.play,
        kind: RdButtonKind.primary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: onPlay,
      ),
      PrimaryAction.downloadAndPlay => RdButton(
        id: 'play',
        group: 'actions',
        label: l.gameDownloadAndPlay,
        icon: RdIcons.cloudDownload,
        kind: RdButtonKind.primary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.download(tile, playWhenReady: true),
      ),
      PrimaryAction.downloading => RdButton(
        id: 'play',
        group: 'actions',
        label: l.installDownloading(((progress ?? 0) * 100).round()),
        icon: RdIcons.pause,
        kind: RdButtonKind.secondary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.pause(tile.id),
        trailing: SizedBox(
          width: 22,
          height: 22,
          child: ProgressRing(value: progress ?? 0, stroke: 3),
        ),
      ),
      PrimaryAction.resume => RdButton(
        id: 'play',
        group: 'actions',
        label: l.gameResumeDownload,
        icon: RdIcons.play,
        kind: RdButtonKind.primary,
        large: true,
        autofocus: true,
        navLabel: tile.name,
        onPressed: () => actions.resume(tile.id),
      ),
    };

    final here = facts?.playtimeHereMinutes;
    final total = facts?.playtimeTotalMinutes;
    final year = detail.releaseYear;
    final chips = <Widget>[
      if (year != null) _HeroChip(icon: RdIcons.calendar, label: '$year'),
      if (facts == null)
        _HeroChip(
          icon: RdIcons.timer,
          label: formatPlaytime(l, detail.playtimeMinutes),
        )
      else ...[
        _HeroChip(
          icon: RdIcons.timer,
          label: (here ?? 0) > 0
              ? l.gamePlayedHere(formatPlaytime(l, here))
              : l.gameNotPlayedHere,
        ),
        if (total != null && total > (here ?? 0))
          _HeroChip(
            icon: RdIcons.devices,
            label: l.gamePlayedAllDevices(formatPlaytime(l, total)),
          ),
      ],
      if (tile.sync_ != SyncBadge.none)
        _HeroChip(
          icon: saveStatusIcon(tile.sync_),
          label: saveStatusLabel(l, tile.sync_),
          alert: tile.sync_ == SyncBadge.conflict,
        ),
    ];

    return LayoutBuilder(
      builder: (context, constraints) {
        final wide = constraints.maxWidth >= 720;
        final coverW = wide ? 200.0 : 128.0;
        final cover = SizedBox(
          key: coverKey,
          width: coverW,
          height: coverW * 4 / 3,
          child: DecoratedBox(
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(context.radii.lg),
              boxShadow: [
                BoxShadow(
                  color: c.shadow,
                  blurRadius: 30,
                  offset: const Offset(0, 14),
                ),
              ],
            ),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(context.radii.lg),
              child: CoverArt(
                name: tile.name,
                color: color,
                coverPath: tile.coverPath,
                platformSlug: tile.platformSlug,
              ),
            ),
          ),
        );
        final info = Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              tile.platformName.toUpperCase(),
              semanticsLabel: tile.platformName,
              style: context.text.labelLarge?.copyWith(
                color: c.onArt.withValues(alpha: 0.85),
                letterSpacing: 1.5,
              ),
            ),
            const SizedBox(height: RdSpace.xs),
            Text(
              tile.name,
              semanticsLabel: tile.name,
              style:
                  (wide
                          ? context.text.displaySmall
                          : context.text.headlineMedium)
                      ?.copyWith(color: c.onArt, height: 1.05),
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
            ),
            const SizedBox(height: RdSpace.md),
            Wrap(spacing: RdSpace.sm, runSpacing: RdSpace.sm, children: chips),
            const SizedBox(height: RdSpace.xl),
            Wrap(
              spacing: RdSpace.md,
              runSpacing: RdSpace.md,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                primaryButton,
                RdIconButton(
                  id: 'favorite',
                  group: 'actions',
                  icon: tile.favorite ? RdIcons.heart : RdIcons.heartOutline,
                  label: tile.favorite
                      ? l.gameRemoveFavourite
                      : l.gameAddFavourite,
                  active: tile.favorite,
                  activeColor: c.favorite,
                  size: 56,
                  onPressed: () => actions.setFavorite(tile, !tile.favorite),
                ),
                RdIconButton(
                  id: 'options',
                  group: 'actions',
                  icon: RdIcons.options,
                  label: l.gameMoreOptions,
                  size: 56,
                  onPressed: onOptions,
                ),
              ],
            ),
          ],
        );
        return Stack(
          children: [
            Positioned.fill(
              child: _HeroArt(
                path: detail.heroPath ?? tile.coverPath,
                color: color,
              ),
            ),
            Padding(
              padding: const EdgeInsets.all(RdSpace.xl),
              child: wide
                  ? Row(
                      crossAxisAlignment: CrossAxisAlignment.center,
                      children: [
                        cover,
                        const SizedBox(width: RdSpace.xxl),
                        Expanded(child: info),
                      ],
                    )
                  : Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        cover,
                        const SizedBox(height: RdSpace.lg),
                        info,
                      ],
                    ),
            ),
          ],
        );
      },
    );
  }
}

/// The header's backdrop: the game's colour at once, then its large art
/// crossfading in (the `hero` duration) with a slow settle from a slight
/// zoom, which reduce motion leaves out. The art is decoded small and
/// scaled up, which softens it like a blur, under the art scrim so text on
/// it stays legible.
class _HeroArt extends StatelessWidget {
  const _HeroArt({required this.path, required this.color});

  final String? path;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final reduce = context.reduceMotion;
    final base = DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [lighten(color, 0.05), darken(color, 0.45)],
        ),
      ),
    );
    final p = path;
    return Stack(
      fit: StackFit.expand,
      children: [
        base,
        if (p != null)
          Image.file(
            File(p),
            // Art is decoration: the item's label says what it is.
            excludeFromSemantics: true,
            fit: BoxFit.cover,
            cacheWidth: 160,
            filterQuality: FilterQuality.medium,
            gaplessPlayback: true,
            errorBuilder: (_, _, _) => const SizedBox.shrink(),
            frameBuilder: (context, child, frame, sync) {
              final shown = sync || frame != null;
              final art = AnimatedOpacity(
                opacity: shown ? 0.55 : 0,
                duration: sync ? Duration.zero : context.motion.hero,
                curve: Curves.easeInOut,
                child: child,
              );
              if (reduce || sync) return art;
              return TweenAnimationBuilder<double>(
                tween: Tween(begin: 1.08, end: shown ? 1.0 : 1.08),
                duration: context.motion.hero * 4,
                curve: Curves.easeOutCubic,
                builder: (_, scale, child) =>
                    Transform.scale(scale: scale, child: child),
                child: art,
              );
            },
          ),
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [
                c.artScrim.withValues(alpha: c.artScrim.a * 0.4),
                c.artScrim,
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _HeroChip extends StatelessWidget {
  const _HeroChip({
    required this.icon,
    required this.label,
    this.alert = false,
  });

  final IconData icon;
  final String label;
  final bool alert;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
      decoration: BoxDecoration(
        color: alert
            ? c.danger.withValues(alpha: 0.85)
            : c.onArt.withValues(alpha: 0.18),
        borderRadius: BorderRadius.circular(context.radii.pill),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          RdIconView(icon, size: 16, color: c.onArt),
          const SizedBox(width: 6),
          Flexible(
            child: Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.labelLarge?.copyWith(color: c.onArt),
            ),
          ),
        ],
      ),
    );
  }
}
