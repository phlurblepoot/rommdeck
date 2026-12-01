import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// The glass shader (`shaders/glass.frag`), loaded once at start-up: the
/// top sheen, the rim highlight and the edge refraction. Without it (widget
/// tests, or a GPU that refuses it) the sheen is a gradient, the rim a plain
/// stroke, and there is no refraction band.
abstract final class GlassShader {
  static ui.FragmentProgram? _program;

  static ui.FragmentProgram? get program => _program;

  static Future<void> load() async {
    try {
      _program = await ui.FragmentProgram.fromAsset('shaders/glass.frag');
    } catch (e) {
      debugPrint('RommDeck: the glass shader is unavailable ($e)');
    }
  }
}

/// A glass surface (design 05 §5.7): a backdrop blur, the theme's glass
/// tint, a soft top sheen, and the shader's rim highlight and edge
/// refraction. With a solid material (performance mode, or a solid theme)
/// it is a translucent panel with a thin rim: no blur, no shader.
class GlassPanel extends StatefulWidget {
  const GlassPanel({
    super.key,
    required this.child,
    this.radius,
    this.padding = EdgeInsets.zero,
    this.strong = false,
    this.tint,
    this.grouped = false,
  });

  final Widget child;

  /// Corner radius; defaults to the theme's panel radius.
  final double? radius;
  final EdgeInsetsGeometry padding;

  /// A denser fill for dialogs and toasts.
  final bool strong;

  /// A colour mixed into the glass tint (by the theme's `tint_mix`).
  final Color? tint;

  /// Share the backdrop read with the nearest [BackdropGroup] (cheaper for
  /// rows of small panels such as the status bar's). Grouped panels must
  /// not overlap each other.
  final bool grouped;

  @override
  State<GlassPanel> createState() => _GlassPanelState();
}

/// How far down a panel its sheen fades out, as a share of its height.
const _sheenFraction = 0.35;

class _GlassPanelState extends State<GlassPanel> {
  // One shader instance per pass, as each holds its own uniforms: the sheen
  // under the content, the rim and refraction over it.
  ui.FragmentShader? _sheenShader;
  ui.FragmentShader? _edgeShader;

  @override
  void dispose() {
    _sheenShader?.dispose();
    _edgeShader?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final t = context.tokens;
    final s = t.surface;
    final radius = widget.radius ?? t.radii.panel;
    final shape = BorderRadius.circular(radius);
    var fill = widget.strong ? c.glassFillStrong : c.glassFill;
    if (widget.tint != null) {
      fill = Color.alphaBlend(widget.tint!.withValues(alpha: s.tintMix), fill);
    }
    final shadow = BoxShadow(
      color: c.shadow,
      blurRadius: s.shadowBlur,
      offset: Offset(0, s.shadowOffset),
    );
    final content = Padding(padding: widget.padding, child: widget.child);

    // One widget structure for glass and solid panels, so switching
    // performance mode never remounts what the panel holds (the shell's
    // page overlay, for one): solid only turns the backdrop filter, the
    // sheen and the shader off.
    final glass = s.glass;
    if (glass) {
      _sheenShader ??= GlassShader.program?.fragmentShader();
      _edgeShader ??= GlassShader.program?.fragmentShader();
    }
    final filter = ui.ImageFilter.blur(
      sigmaX: glass ? s.blur : 0,
      sigmaY: glass ? s.blur : 0,
    );
    final painted = CustomPaint(
      painter: _GlassFill(
        fill: fill,
        sheen: glass
            ? c.glassRim.withValues(alpha: c.glassRim.a * s.sheen)
            : Colors.transparent,
        radius: radius,
        shader: glass ? _sheenShader : null,
      ),
      foregroundPainter: _GlassEdge(
        shader: glass ? _edgeShader : null,
        radius: radius,
        rimWidth: s.rimWidth,
        refraction: glass ? s.refraction : 0,
        rim: c.glassRim,
        shade: c.shadow,
      ),
      child: content,
    );
    return DecoratedBox(
      decoration: BoxDecoration(borderRadius: shape, boxShadow: [shadow]),
      child: ClipRRect(
        borderRadius: shape,
        child: widget.grouped
            ? BackdropFilter.grouped(
                enabled: glass,
                filter: filter,
                child: painted,
              )
            : BackdropFilter(enabled: glass, filter: filter, child: painted),
      ),
    );
  }
}

/// Sets the glass shader's uniforms, in `glass.frag`'s order.
void _setGlassUniforms(
  ui.FragmentShader shader, {
  required Size size,
  required double radius,
  required double rimWidth,
  required double refraction,
  required Color rim,
  required Color shade,
  required Color sheen,
  required double sheenHeight,
}) {
  var i = 0;
  void f(double v) => shader.setFloat(i++, v);
  f(size.width);
  f(size.height);
  f(radius);
  f(rimWidth);
  f(refraction);
  for (final c in [rim, shade, sheen]) {
    f(c.r);
    f(c.g);
    f(c.b);
    f(c.a);
  }
  f(sheenHeight);
}

/// The tint and the soft sheen across the top (the shader's sheen pass, or
/// a gradient without the shader).
class _GlassFill extends CustomPainter {
  const _GlassFill({
    required this.fill,
    required this.sheen,
    required this.radius,
    required this.shader,
  });

  final Color fill;
  final Color sheen;
  final double radius;
  final ui.FragmentShader? shader;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) return;
    final rect = Offset.zero & size;
    final corner = Radius.circular(radius);
    canvas.drawRRect(
      RRect.fromRectAndRadius(rect, corner),
      Paint()..color = fill,
    );
    if (sheen.a == 0) return;
    // Only the band the sheen covers is drawn; the panel's clip rounds it.
    final height = size.height * _sheenFraction;
    final band = Rect.fromLTWH(0, 0, size.width, height);
    final shader = this.shader;
    if (shader == null) {
      canvas.drawRect(
        band,
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [sheen, sheen.withValues(alpha: 0)],
          ).createShader(band),
      );
      return;
    }
    _setGlassUniforms(
      shader,
      size: size,
      radius: radius,
      rimWidth: 0,
      refraction: 0,
      rim: Colors.transparent,
      shade: Colors.transparent,
      sheen: sheen,
      sheenHeight: height,
    );
    canvas.drawRect(band, Paint()..shader = shader);
  }

  @override
  bool shouldRepaint(_GlassFill old) =>
      old.shader != shader ||
      old.fill != fill ||
      old.sheen != sheen ||
      old.radius != radius;
}

/// The rim highlight and edge refraction (the shader), or a plain rim.
class _GlassEdge extends CustomPainter {
  const _GlassEdge({
    required this.shader,
    required this.radius,
    required this.rimWidth,
    required this.refraction,
    required this.rim,
    required this.shade,
  });

  final ui.FragmentShader? shader;
  final double radius;
  final double rimWidth;
  final double refraction;
  final Color rim;
  final Color shade;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) return;
    final rect = Offset.zero & size;
    final shader = this.shader;
    if (shader == null) {
      final w = rimWidth;
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          rect.deflate(w / 2),
          Radius.circular((radius - w / 2).clamp(0, radius)),
        ),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = w
          ..color = rim,
      );
      return;
    }
    _setGlassUniforms(
      shader,
      size: size,
      radius: radius,
      rimWidth: rimWidth,
      refraction: refraction,
      rim: rim,
      shade: shade,
      sheen: Colors.transparent,
      sheenHeight: 1,
    );
    canvas.drawRect(rect, Paint()..shader = shader);
  }

  @override
  bool shouldRepaint(_GlassEdge old) =>
      old.shader != shader ||
      old.radius != radius ||
      old.rimWidth != rimWidth ||
      old.refraction != refraction ||
      old.rim != rim ||
      old.shade != shade;
}

/// A small glass pill: the status bar's indicators, chips.
class GlassPill extends StatelessWidget {
  const GlassPill({
    super.key,
    required this.child,
    this.padding,
    this.tint,
    this.grouped = false,
  });

  final Widget child;
  final EdgeInsetsGeometry? padding;
  final Color? tint;
  final bool grouped;

  @override
  Widget build(BuildContext context) {
    return GlassPanel(
      radius: context.radii.pill,
      tint: tint,
      grouped: grouped,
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
