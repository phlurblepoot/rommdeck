import 'dart:math' as math;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/bridge.dart';
import '../nav/nav_controller.dart';
import '../theme/tokens.dart';
import 'shell_state.dart';

/// A controller button glyph (design 05 §5.1): RommDeck's own simple
/// drawings (letters, the four PlayStation shapes, pills, a position
/// diamond) of the glyph the core picked for the controller in use
/// (`api::shell::button_glyphs`). No vendor artwork.
class ButtonGlyphView extends StatelessWidget {
  const ButtonGlyphView(this.glyph, {super.key, this.size = 26});

  final ButtonGlyph glyph;
  final double size;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final fill = c.text.withValues(alpha: c.isDark ? 0.9 : 0.85);
    final ink = c.base;
    final Widget drawn = switch (glyph.shape) {
      GlyphShape.letter => _disc(
        fill,
        Text(
          glyph.text,
          style: context.text.labelMedium?.copyWith(
            color: ink,
            fontWeight: FontWeight.w700,
            height: 1,
          ),
        ),
      ),
      GlyphShape.bumper ||
      GlyphShape.trigger ||
      GlyphShape.pill => _pill(context, fill, ink),
      GlyphShape.stick => Container(
        width: size,
        height: size,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          border: Border.all(color: fill, width: size * 0.09),
        ),
        child: Text(
          glyph.text,
          style: context.text.labelSmall?.copyWith(
            color: c.text,
            fontSize: size * 0.34,
            fontWeight: FontWeight.w700,
            height: 1,
          ),
        ),
      ),
      _ => _disc(
        fill,
        CustomPaint(
          size: Size.square(size),
          painter: _GlyphPainter(glyph.shape, glyph.position, ink),
        ),
      ),
    };
    return Semantics(label: glyph.text, excludeSemantics: true, child: drawn);
  }

  Widget _disc(Color fill, Widget child) => Container(
    width: size,
    height: size,
    alignment: Alignment.center,
    decoration: BoxDecoration(shape: BoxShape.circle, color: fill),
    child: child,
  );

  Widget _pill(BuildContext context, Color fill, Color ink) {
    final trigger = glyph.shape == GlyphShape.trigger;
    final r = context.radii.sm;
    return Container(
      height: size,
      constraints: BoxConstraints(minWidth: size * 1.3),
      padding: EdgeInsets.symmetric(horizontal: size * 0.27),
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: fill,
        // A trigger is rounder on top, like the button itself.
        borderRadius: trigger
            ? BorderRadius.vertical(
                top: Radius.circular(size / 2),
                bottom: Radius.circular(r),
              )
            : BorderRadius.circular(r),
      ),
      child: Text(
        glyph.text,
        style: context.text.labelSmall?.copyWith(
          color: ink,
          fontWeight: FontWeight.w700,
          height: 1,
        ),
      ),
    );
  }
}

/// The shapes drawn inside a disc: PlayStation's four, the position
/// diamond, Menu, View, plus, minus and the D-pad.
class _GlyphPainter extends CustomPainter {
  const _GlyphPainter(this.shape, this.position, this.ink);

  final GlyphShape shape;
  final FacePosition? position;
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    final s = size.shortestSide;
    final o = size.center(Offset.zero);
    final stroke = Paint()
      ..color = ink
      ..style = PaintingStyle.stroke
      ..strokeWidth = s * 0.085
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final solid = Paint()..color = ink;
    final r = s * 0.22;
    switch (shape) {
      case GlyphShape.cross:
        canvas.drawLine(o + Offset(-r, -r), o + Offset(r, r), stroke);
        canvas.drawLine(o + Offset(r, -r), o + Offset(-r, r), stroke);
      case GlyphShape.circle:
        canvas.drawCircle(o, r * 1.05, stroke);
      case GlyphShape.square:
        canvas.drawRect(Rect.fromCircle(center: o, radius: r * 0.9), stroke);
      case GlyphShape.triangle:
        final h = r * 1.15;
        final path = Path()
          ..moveTo(o.dx, o.dy - h)
          ..lineTo(o.dx + h * math.cos(math.pi / 6), o.dy + h / 2)
          ..lineTo(o.dx - h * math.cos(math.pi / 6), o.dy + h / 2)
          ..close();
        canvas.drawPath(path, stroke);
      case GlyphShape.position:
        final d = s * 0.26;
        final dot = s * 0.1;
        final places = {
          FacePosition.top: Offset(0, -d),
          FacePosition.right: Offset(d, 0),
          FacePosition.bottom: Offset(0, d),
          FacePosition.left: Offset(-d, 0),
        };
        final thin = Paint()
          ..color = ink.withValues(alpha: ink.a * 0.7)
          ..style = PaintingStyle.stroke
          ..strokeWidth = s * 0.05;
        for (final MapEntry(:key, :value) in places.entries) {
          if (key == position) {
            canvas.drawCircle(o + value, dot * 1.25, solid);
          } else {
            canvas.drawCircle(o + value, dot * 0.8, thin);
          }
        }
      case GlyphShape.menu:
        for (final dy in [-r * 0.75, 0.0, r * 0.75]) {
          canvas.drawLine(
            o + Offset(-r * 0.9, dy),
            o + Offset(r * 0.9, dy),
            stroke..strokeWidth = s * 0.07,
          );
        }
      case GlyphShape.view:
        final w = r * 1.1;
        stroke.strokeWidth = s * 0.065;
        canvas.drawRect(
          Rect.fromLTWH(o.dx - w, o.dy - w * 0.75, w * 1.3, w * 1.0),
          stroke,
        );
        canvas.drawRect(
          Rect.fromLTWH(o.dx - w * 0.3, o.dy - w * 0.25, w * 1.3, w * 1.0),
          stroke,
        );
      case GlyphShape.plus:
        canvas.drawLine(o + Offset(-r, 0), o + Offset(r, 0), stroke);
        canvas.drawLine(o + Offset(0, -r), o + Offset(0, r), stroke);
      case GlyphShape.minus:
        canvas.drawLine(o + Offset(-r, 0), o + Offset(r, 0), stroke);
      case GlyphShape.dpad:
        final arm = r * 1.25;
        final width = s * 0.2;
        final rr = Radius.circular(width * 0.3);
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromCenter(center: o, width: arm * 2, height: width),
            rr,
          ),
          solid,
        );
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromCenter(center: o, width: width, height: arm * 2),
            rr,
          ),
          solid,
        );
      case GlyphShape.letter ||
          GlyphShape.bumper ||
          GlyphShape.trigger ||
          GlyphShape.pill ||
          GlyphShape.stick:
        break;
    }
  }

  @override
  bool shouldRepaint(_GlyphPainter old) =>
      old.shape != shape || old.position != position || old.ink != ink;
}

/// The glyph of the button that performs [command] on the controller in
/// use, with the Nintendo layout applied.
class CommandGlyph extends ConsumerWidget {
  const CommandGlyph(this.command, {super.key, this.size = 26});

  final NavCommand command;
  final double size;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final glyph = ref.watch(
      buttonGlyphsProvider.select((g) => g[navActionFor(command)]),
    );
    if (glyph == null) return SizedBox.square(dimension: size);
    return ButtonGlyphView(glyph, size: size);
  }
}
