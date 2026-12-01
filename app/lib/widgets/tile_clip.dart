import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// A tile's outline from the theme (07 §7.2 `tile_shape` and `tile_corner`):
/// circular corners, or continuous (superellipse) ones for squircles.
typedef TileOutline = ({double radius, bool continuous});

/// The outline of a tile of [size]. An explicit [radius] wins (Home passes
/// one for tiles bigger than a cell); the corners stay the look's kind.
TileOutline tileOutline(BuildContext context, Size size, {double? radius}) {
  final layout = context.tokens.layout;
  if (radius != null) {
    return (radius: radius, continuous: layout.continuousCorners);
  }
  // A library tile is one cell; Home passes the radius for bigger tiles.
  final r = size.isFinite && !size.isEmpty
      ? layout.tileRadius(size.shortestSide)
      : context.radii.lg;
  return (radius: r, continuous: layout.continuousCorners);
}

/// Clips a tile to its outline, over the tile background, with the
/// theme's tile border on top.
class TileClip extends StatelessWidget {
  const TileClip({super.key, required this.outline, required this.child});

  final TileOutline outline;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final radius = BorderRadius.circular(outline.radius);
    final filled = ColoredBox(color: c.tileBackground, child: child);
    final clipped = outline.continuous
        ? ClipRSuperellipse(borderRadius: radius, child: filled)
        : ClipRRect(borderRadius: radius, child: filled);
    final side = BorderSide(
      color: c.tileBorder,
      width: context.tokens.layout.tileBorderWidth,
    );
    final ShapeBorder border = outline.continuous
        ? RoundedSuperellipseBorder(borderRadius: radius, side: side)
        : RoundedRectangleBorder(borderRadius: radius, side: side);
    return DecoratedBox(
      decoration: ShapeDecoration(shape: border),
      position: DecorationPosition.foreground,
      child: clipped,
    );
  }
}
