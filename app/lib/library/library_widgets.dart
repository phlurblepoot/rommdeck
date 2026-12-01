import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/cover_art.dart';
import '../widgets/rd_icon_view.dart';

/// Behind a library page: the focused game's art, crossfading as focus
/// moves (05 §5.3, §5.8: the hero crossfade). The cover is decoded tiny and
/// scaled up, which softens it like a blur at almost no cost, then washed
/// towards the panel so text stays legible.
class LibraryBackdrop extends StatelessWidget {
  const LibraryBackdrop({
    super.key,
    required this.focused,
    this.strength = 0.3,
  });

  final ValueListenable<GameTile?> focused;

  /// How much of the art shows through (0–1).
  final double strength;

  @override
  Widget build(BuildContext context) {
    return RepaintBoundary(
      child: ValueListenableBuilder<GameTile?>(
        valueListenable: focused,
        builder: (context, tile, _) => AnimatedSwitcher(
          duration: context.motion.hero,
          switchInCurve: Curves.easeInOut,
          switchOutCurve: Curves.easeInOut,
          layoutBuilder: (current, previous) =>
              Stack(fit: StackFit.expand, children: [...previous, ?current]),
          child: tile == null
              ? const SizedBox.expand(key: ValueKey('none'))
              : _BackdropArt(
                  key: ValueKey(tile.id),
                  tile: tile,
                  strength: strength,
                ),
        ),
      ),
    );
  }
}

class _BackdropArt extends StatelessWidget {
  const _BackdropArt({super.key, required this.tile, required this.strength});

  final GameTile tile;
  final double strength;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final color = Color(tile.color);
    final path = tile.coverPath;
    final Widget art = path == null
        ? DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topRight,
                end: Alignment.bottomLeft,
                colors: [lighten(color, 0.2), color, darken(color, 0.3)],
              ),
            ),
          )
        : Image.file(
            File(path),
            fit: BoxFit.cover,
            // Tiny on purpose: scaled up, it reads as a soft blur.
            cacheWidth: 40,
            filterQuality: FilterQuality.medium,
            gaplessPlayback: true,
            errorBuilder: (_, _, _) => ColoredBox(color: color),
          );
    final wash = c.glassFillStrong;
    return Stack(
      fit: StackFit.expand,
      children: [
        Opacity(opacity: strength.clamp(0.0, 1.0), child: art),
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [
                wash.withValues(alpha: 0.15),
                wash.withValues(alpha: 0.45),
                wash.withValues(alpha: 0.85),
              ],
              stops: const [0, 0.55, 1],
            ),
          ),
        ),
      ],
    );
  }
}

/// The letter (or year, or month) a jump landed on, shown large in the
/// middle of the page for a moment (05 §5.1: L3/R3).
class JumpIndicator extends StatelessWidget {
  const JumpIndicator({super.key, required this.label});

  final ValueListenable<String?> label;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return IgnorePointer(
      child: ValueListenableBuilder<String?>(
        valueListenable: label,
        builder: (context, text, _) => AnimatedOpacity(
          opacity: text == null ? 0 : 1,
          duration: context.motion.fast,
          child: Center(
            child: Semantics(
              liveRegion: true,
              label: text,
              child: Container(
                constraints: const BoxConstraints(
                  minWidth: 132,
                  minHeight: 132,
                ),
                padding: const EdgeInsets.symmetric(horizontal: RdSpace.xl),
                decoration: BoxDecoration(
                  color: c.glassFillStrong,
                  borderRadius: BorderRadius.circular(context.radii.xl),
                  border: Border.all(color: c.glassRim),
                  boxShadow: [
                    BoxShadow(
                      color: c.shadow,
                      blurRadius: context.tokens.surface.shadowBlur,
                      offset: Offset(0, context.tokens.surface.shadowOffset),
                    ),
                  ],
                ),
                // Only as wide as the letter (or year, or month) needs.
                child: Center(
                  widthFactor: 1,
                  heightFactor: 1,
                  // The letter in the accent gradient, in either mode.
                  child: ShaderMask(
                    shaderCallback: c.accent.createShader,
                    blendMode: BlendMode.srcIn,
                    child: Text(
                      text ?? '',
                      key: const ValueKey('jump-indicator'),
                      style: context.text.displayMedium?.copyWith(
                        color: c.text,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Where the page finds the layout on screen, for L3/R3. A layout claims it
/// when it starts and lets go when it ends, so during a crossfade between
/// layouts the incoming one has it.
class JumpSlot {
  LibraryJumpTarget? target;

  void claim(LibraryJumpTarget t) => target = t;

  void release(LibraryJumpTarget t) {
    if (identical(target, t)) target = null;
  }
}

/// A layout that L3/R3 can jump through: the list it shows and where its
/// focus is in it, and a way to move there.
abstract interface class LibraryJumpTarget {
  /// The list jumps step through and the focused position in it; null when
  /// nothing jumpable has focus.
  (LibraryQuery, int)? get jumpFrom;

  /// Show and focus the game at [index] of that list.
  void jumpTo(int index);
}

/// Focuses the game at [index] once its tile is built: the page holding it
/// may still be loading, so this tries for a few frames.
void focusIndexWhenBuilt({
  required BuildContext context,
  required int index,
  required String? Function(int index) navIdAt,
  int frames = 90,
}) {
  final nav = NavRoot.of(context);
  void attempt(int left) {
    final id = navIdAt(index);
    if (id != null && nav.focusId(id, reveal: false)) return;
    if (left <= 0 || !context.mounted) return;
    SchedulerBinding.instance.addPostFrameCallback((_) => attempt(left - 1));
    SchedulerBinding.instance.ensureVisualUpdate();
  }

  SchedulerBinding.instance.addPostFrameCallback((_) => attempt(frames));
  SchedulerBinding.instance.ensureVisualUpdate();
}

/// Scrolls [controller] so [offset] shows, animated unless motion is
/// reduced or the distance is long (a long glide over thousands of covers
/// would decode them all).
void scrollToOffset(
  BuildContext context,
  ScrollController controller,
  double offset,
) {
  if (!controller.hasClients) return;
  final position = controller.position;
  final target = offset.clamp(
    position.minScrollExtent,
    position.maxScrollExtent,
  );
  final distance = (target - position.pixels).abs();
  if (context.reduceMotion ||
      distance > position.viewportDimension * 3 ||
      distance < 1) {
    controller.jumpTo(target);
  } else {
    controller.animateTo(
      target,
      duration: context.motion.medium,
      curve: context.motion.curve,
    );
  }
}

/// A game's install state in a few words.
String installLabel(InstallStatus s) => switch (s) {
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

String saveStatusLabel(SyncBadge b) => switch (b) {
  SyncBadge.synced => 'Save synced',
  SyncBadge.pending => 'Sync waiting',
  SyncBadge.conflict => 'Save conflict',
  SyncBadge.offline => 'Offline',
  SyncBadge.none => 'No save',
};

Color? saveStatusColor(RdColors c, SyncBadge b) => switch (b) {
  SyncBadge.synced => c.success,
  SyncBadge.pending || SyncBadge.offline => c.warning,
  SyncBadge.conflict => c.danger,
  SyncBadge.none => null,
};

IconData saveStatusIcon(SyncBadge b) => switch (b) {
  SyncBadge.synced => RdIcons.synced,
  SyncBadge.pending => RdIcons.sync,
  SyncBadge.offline => RdIcons.cloudOff,
  SyncBadge.conflict => RdIcons.syncProblem,
  SyncBadge.none => RdIcons.save,
};

/// A loading tile: the theme's chip colour in the tile's shape.
class SkeletonTile extends StatelessWidget {
  const SkeletonTile({super.key, this.radius});

  final double? radius;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: context.rd.chip,
      borderRadius: BorderRadius.circular(radius ?? context.radii.lg),
    ),
  );
}

/// A small chip of text with an icon, for counts and states on art and
/// panels.
class StatChip extends StatelessWidget {
  const StatChip(
    this.text, {
    super.key,
    this.icon,
    this.color,
    this.onArt = false,
  });

  final String text;
  final IconData? icon;
  final Color? color;

  /// Drawn over art: the art scrim behind, on-art text.
  final bool onArt;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final fg = color ?? (onArt ? c.onArt : c.text);
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: RdSpace.sm + 2,
        vertical: RdSpace.xs,
      ),
      decoration: BoxDecoration(
        color: onArt ? c.artScrim : c.chip,
        borderRadius: BorderRadius.circular(context.radii.pill),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icon != null) ...[
            RdIconView(icon, size: 14, color: fg),
            const SizedBox(width: RdSpace.xs),
          ],
          Text(text, style: context.text.labelMedium?.copyWith(color: fg)),
        ],
      ),
    );
  }
}

/// "Played 3 hours" or "Never played" for a summary.
String playtimeLine(int minutes) =>
    minutes == 0 ? 'Not played yet' : 'Played ${formatPlaytime(minutes)}';

/// The pager of a list, for widgets that only read items.
LibraryPager pagerOf(WidgetRef ref, LibraryQuery query) =>
    ref.read(libraryPagerProvider(query).notifier);

/// Snaps a fling to the nearest card.
class SnapPhysics extends ScrollPhysics {
  const SnapPhysics(this.extent, {super.parent});

  final double extent;

  @override
  SnapPhysics applyTo(ScrollPhysics? ancestor) =>
      SnapPhysics(extent, parent: buildParent(ancestor));

  @override
  Simulation? createBallisticSimulation(
    ScrollMetrics position,
    double velocity,
  ) {
    if ((velocity <= 0 && position.pixels <= position.minScrollExtent) ||
        (velocity >= 0 && position.pixels >= position.maxScrollExtent)) {
      return super.createBallisticSimulation(position, velocity);
    }
    final projected = position.pixels + velocity * 0.25;
    final target = ((projected / extent).round() * extent).clamp(
      position.minScrollExtent,
      position.maxScrollExtent,
    );
    if ((target - position.pixels).abs() < toleranceFor(position).distance) {
      return null;
    }
    return ScrollSpringSimulation(
      spring,
      position.pixels,
      target,
      velocity,
      tolerance: toleranceFor(position),
    );
  }

  @override
  bool get allowImplicitScrolling => true;
}
