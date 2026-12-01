import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../core/providers.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'cover_art.dart';
import 'tile_clip.dart';
import 'rd_icon_view.dart';

/// A game tile: cover art plus badges (design 05 §5.2). Cover art is never
/// greyed out; state shows as small badges.
class GameTileCard extends StatelessWidget {
  const GameTileCard({
    super.key,
    required this.tile,
    required this.navId,
    this.group,
    this.onOpen,
    this.onOptions,
    this.autofocus = false,
    this.titleScale = 1,
    this.radius,
    this.confirmLabel,
    this.onFocusChange,
    this.showTitle = true,
  });

  final GameTile tile;
  final String navId;
  final String? group;
  final VoidCallback? onOpen;
  final VoidCallback? onOptions;
  final bool autofocus;
  final double titleScale;

  /// A fixed corner radius; by default the theme's tile shape decides.
  final double? radius;

  /// The (A) hint while focused: "Open" (the default), or Home's edit
  /// action.
  final String? confirmLabel;

  /// Called when the tile gains or loses focus.
  final ValueChanged<bool>? onFocusChange;

  /// The title on placeholder art (layouts that print it beside the tile
  /// turn it off).
  final bool showTitle;

  @override
  Widget build(BuildContext context) {
    final color = Color(tile.color);
    final l = context.l10n;
    return LayoutBuilder(
      builder: (context, constraints) {
        final outline = tileOutline(
          context,
          constraints.biggest,
          radius: radius,
        );
        return NavFocusable(
          id: navId,
          group: group,
          label: tile.name,
          semanticLabel: gameSemanticLabel(l, tile),
          color: color,
          confirmLabel: confirmLabel ?? l.hintOpen,
          onConfirm: onOpen,
          onOptions: onOptions,
          autofocus: autofocus,
          radius: outline.radius,
          continuous: outline.continuous,
          onFocusChange: onFocusChange,
          // The title on placeholder art grows to 1.5× at most; the
          // semantics label has all of it (05 §5.10).
          child: TileClip(
            outline: outline,
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: kCaptionTextScale,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  CoverArt(
                    name: tile.name,
                    color: color,
                    coverPath: tile.coverPath,
                    platformSlug: tile.platformSlug,
                    titleScale: titleScale,
                    showTitle: showTitle,
                  ),
                  Positioned(
                    top: RdSpace.sm,
                    right: RdSpace.sm,
                    child: GameBadges(tile: tile),
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}

/// Favourite heart, sync dot, cloud for "not downloaded", and a progress ring
/// while downloading.
class GameBadges extends ConsumerWidget {
  const GameBadges({super.key, required this.tile, this.size = 26});

  final GameTile tile;
  final double size;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final live = ref.watch(downloadProgressProvider);
    final progress = progressFor(live, tile);
    final c = context.rd;
    final badges = <Widget>[];
    if (tile.sync_ == SyncBadge.conflict || tile.sync_ == SyncBadge.pending) {
      badges.add(
        _Badge(
          size: size,
          child: Container(
            width: size * 0.38,
            height: size * 0.38,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: tile.sync_ == SyncBadge.conflict ? c.danger : c.warning,
            ),
          ),
        ),
      );
    }
    if (tile.favorite) {
      badges.add(
        _Badge(
          size: size,
          child: RdIconView(
            RdIcons.heart,
            size: size * 0.58,
            color: c.favorite,
          ),
        ),
      );
    }
    if (progress != null) {
      badges.add(
        _Badge(
          size: size,
          child: SizedBox(
            width: size * 0.66,
            height: size * 0.66,
            child: ProgressRing(
              value: progress,
              color: c.onArt,
              track: c.onArt.withValues(alpha: 0.24),
              stroke: 2.6,
            ),
          ),
        ),
      );
    } else if (tile.install is InstallStatus_NotInstalled ||
        tile.install is InstallStatus_Missing) {
      badges.add(
        _Badge(
          size: size,
          child: RdIconView(RdIcons.cloud, size: size * 0.6, color: c.onArt),
        ),
      );
    } else if (tile.install is InstallStatus_Failed) {
      badges.add(
        _Badge(
          size: size,
          child: RdIconView(RdIcons.error, size: size * 0.6, color: c.danger),
        ),
      );
    }
    if (badges.isEmpty) return const SizedBox.shrink();
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final b in badges)
          Padding(padding: const EdgeInsets.only(left: 4), child: b),
      ],
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge({required this.child, required this.size});

  final Widget child;
  final double size;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: context.rd.artScrim,
        shape: BoxShape.circle,
      ),
      child: child,
    );
  }
}

/// A circular progress indicator drawn by hand (no Material dependency).
class ProgressRing extends StatelessWidget {
  const ProgressRing({
    super.key,
    required this.value,
    this.color,
    this.track,
    this.stroke = 3,
  });

  final double value;
  final Color? color;
  final Color? track;
  final double stroke;

  @override
  Widget build(BuildContext context) {
    return TweenAnimationBuilder<double>(
      tween: Tween(end: value.clamp(0.0, 1.0)),
      duration: context.motion.medium,
      builder: (context, v, _) => CustomPaint(
        painter: _RingPainter(
          v,
          color ?? context.rd.accentColor,
          track ?? context.rd.chip,
          stroke,
        ),
      ),
    );
  }
}

class _RingPainter extends CustomPainter {
  _RingPainter(this.value, this.color, this.track, this.stroke);

  final double value;
  final Color color;
  final Color track;
  final double stroke;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = (Offset.zero & size).deflate(stroke / 2);
    final base = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = stroke
      ..color = track;
    canvas.drawArc(rect, 0, math.pi * 2, false, base);
    canvas.drawArc(
      rect,
      -math.pi / 2,
      math.pi * 2 * value,
      false,
      base
        ..color = color
        ..strokeCap = StrokeCap.round,
    );
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.value != value || old.color != color || old.track != track;
}

/// A linear progress bar with the accent gradient.
class ProgressBar extends StatelessWidget {
  const ProgressBar({
    super.key,
    required this.value,
    this.height = 8,
    this.paused = false,
  });

  final double value;
  final double height;
  final bool paused;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return ClipRRect(
      borderRadius: BorderRadius.circular(height),
      child: SizedBox(
        height: height,
        child: Stack(
          fit: StackFit.expand,
          children: [
            ColoredBox(color: c.chip),
            TweenAnimationBuilder<double>(
              tween: Tween(end: value.clamp(0.0, 1.0)),
              duration: context.motion.medium,
              builder: (context, v, _) => FractionallySizedBox(
                alignment: Alignment.centerLeft,
                widthFactor: v,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: paused ? null : c.accent,
                    color: paused ? c.textFaint : null,
                    borderRadius: BorderRadius.circular(height),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
