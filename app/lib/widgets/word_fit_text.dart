import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

/// A caption on fixed-size art whose words never break in the middle: when
/// the longest word is wider than the space (a long name, large text, 05
/// §5.10), the font shrinks until it fits, down to [minScale] of [style]'s
/// size. The whole text still wraps and ends with an ellipsis after
/// [maxLines]. A word too long even at [minScale] ends its line with an
/// ellipsis instead of breaking ("Entertainm…").
class WordFitText extends StatelessWidget {
  const WordFitText(
    this.text, {
    super.key,
    required this.style,
    this.maxLines = 2,
    this.minScale = 0.5,
  });

  final String text;
  final TextStyle style;
  final int maxLines;
  final double minScale;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      final width = constraints.maxWidth;
      final size = style.fontSize;
      if (!width.isFinite || size == null) return _text(text, style);
      final scaler = MediaQuery.textScalerOf(context);
      final direction = Directionality.of(context);
      double measure(String s, TextStyle st) {
        final painter = TextPainter(
          text: TextSpan(text: s, style: st),
          textScaler: scaler,
          textDirection: direction,
          maxLines: 1,
        )..layout();
        final w = painter.width;
        painter.dispose();
        return w;
      }

      final words = [
        for (final w in text.split(RegExp(r'\s+')))
          if (w.isNotEmpty) w,
      ];
      double widest(TextStyle st) =>
          words.fold(0.0, (m, w) => math.max(m, measure(w, st)));

      // Width does not follow the font size exactly (letter spacing,
      // rounding), so measure again at each size tried.
      var fitted = style;
      var factor = 1.0;
      var w = widest(fitted);
      for (var i = 0; i < 4 && w > width && factor > minScale; i++) {
        factor = math.max(minScale, factor * width / w * 0.98);
        fitted = style.copyWith(fontSize: size * factor);
        w = widest(fitted);
      }
      if (w <= width || maxLines == 1) {
        return _text(text, fitted, maxLines: maxLines);
      }

      // Some word does not fit even at the smallest size: break the lines
      // here, at spaces only, each line ending in an ellipsis if it must.
      final lines = <String>[];
      var line = '';
      for (final (i, word) in words.indexed) {
        final next = line.isEmpty ? word : '$line $word';
        if (line.isEmpty || measure(next, fitted) <= width) {
          line = next;
          continue;
        }
        lines.add(line);
        // The last line takes the rest.
        line = lines.length >= maxLines - 1 ? words.sublist(i).join(' ') : word;
        if (lines.length >= maxLines - 1) break;
      }
      if (line.isNotEmpty) lines.add(line);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [for (final l in lines) _text(l, fitted, maxLines: 1)],
      );
    },
  );

  Widget _text(String s, TextStyle st, {int? maxLines}) => Text(
    s,
    maxLines: maxLines ?? this.maxLines,
    softWrap: maxLines != 1,
    overflow: TextOverflow.ellipsis,
    style: st,
  );
}
