// Captions on art never break a word in the middle (design 05 §5.10). The
// test font draws every character 1 em wide, so widths are exact.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/widgets/word_fit_text.dart';

Future<List<Text>> _pump(
  WidgetTester tester,
  String text, {
  required double width,
  double scale = 1.0,
}) async {
  await tester.pumpWidget(
    MediaQuery(
      data: MediaQueryData(textScaler: TextScaler.linear(scale)),
      child: Directionality(
        textDirection: TextDirection.ltr,
        child: Center(
          child: SizedBox(
            width: width,
            child: WordFitText(text, style: const TextStyle(fontSize: 20)),
          ),
        ),
      ),
    ),
  );
  return tester.widgetList<Text>(find.byType(Text)).toList();
}

void main() {
  testWidgets('a caption that fits keeps its size', (tester) async {
    final texts = await _pump(tester, 'Sky Garden', width: 200);
    expect(texts.single.data, 'Sky Garden');
    expect(texts.single.style!.fontSize, 20);
  });

  testWidgets('a word wider than the tile shrinks the caption until it '
      'fits', (tester) async {
    // "Favourites" is 200 px at 20 px.
    final texts = await _pump(tester, 'Favourites', width: 150);
    expect(texts.single.data, 'Favourites');
    final size = texts.single.style!.fontSize!;
    expect(size, lessThan(20));
    expect(size * 'Favourites'.length, lessThanOrEqualTo(150));
    expect(tester.takeException(), isNull);
  });

  testWidgets('larger text shrinks the same way', (tester) async {
    // 400 px at 20 px and 2×.
    final texts = await _pump(tester, 'Favourites', width: 300, scale: 2);
    final size = texts.single.style!.fontSize!;
    expect(size, lessThan(20));
    expect(size * 2 * 'Favourites'.length, lessThanOrEqualTo(300));
  });

  testWidgets('a word too long even at half size ends its line with an '
      'ellipsis instead of breaking', (tester) async {
    // "Entertainment" is 130 px at the smallest size, 10 px.
    final texts = await _pump(
      tester,
      'Nintendo Entertainment System',
      width: 100,
    );
    expect(texts.map((t) => t.data), ['Nintendo', 'Entertainment System']);
    for (final t in texts) {
      expect(t.style!.fontSize, 10);
      expect(t.maxLines, 1);
      expect(t.overflow, TextOverflow.ellipsis);
    }
  });
}
