import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// A glass surface: backdrop blur, a translucent fill and a rim highlight
/// (design 05 §5.7). The edge-refraction shader arrives in Milestone 2.
class GlassPanel extends StatelessWidget {
  const GlassPanel({
    super.key,
    required this.child,
    this.radius = RdRadius.xl,
    this.padding = EdgeInsets.zero,
    this.strong = false,
    this.blur = RdGlass.blur,
    this.tint,
  });

  final Widget child;
  final double radius;
  final EdgeInsetsGeometry padding;

  /// A denser fill for dialogs and toasts.
  final bool strong;
  final double blur;

  /// Optional colour mixed into the fill.
  final Color? tint;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final shape = BorderRadius.circular(radius);
    var fill = strong ? c.glassFillStrong : c.glassFill;
    if (tint != null) {
      fill = Color.alphaBlend(tint!.withValues(alpha: 0.10), fill);
    }
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: shape,
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: c.isDark ? 0.35 : 0.08),
            blurRadius: 30,
            offset: const Offset(0, 12),
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: shape,
        child: BackdropFilter(
          filter: ui.ImageFilter.blur(sigmaX: blur, sigmaY: blur),
          child: DecoratedBox(
            decoration: BoxDecoration(borderRadius: shape, color: fill),
            child: _sheen(c, shape),
          ),
        ),
      ),
    );
  }

  Widget _sheen(RdColors c, BorderRadius shape) {
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: shape,
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Colors.white.withValues(alpha: c.isDark ? 0.06 : 0.30),
            Colors.white.withValues(alpha: 0),
          ],
          stops: const [0, 0.35],
        ),
        border: Border.all(color: c.glassRim, width: 1),
      ),
      child: Padding(padding: padding, child: child),
    );
  }
}

/// A small translucent pill used in the status bar and for chips.
class GlassPill extends StatelessWidget {
  const GlassPill({super.key, required this.child, this.padding, this.tint});

  final Widget child;
  final EdgeInsetsGeometry? padding;
  final Color? tint;

  @override
  Widget build(BuildContext context) {
    return GlassPanel(
      radius: RdRadius.pill,
      blur: RdGlass.blur,
      tint: tint,
      padding:
          padding ??
          const EdgeInsets.symmetric(
            horizontal: RdSpace.md,
            vertical: RdSpace.sm - 2,
          ),
      child: child,
    );
  }
}
