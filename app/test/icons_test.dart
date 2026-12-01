import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/theme/tokens.dart';
import 'package:rommdeck/widgets/rd_icon_view.dart';

/// The icon set and style each look names (docs/design/looks/*.json).
Map<String, ({String set, String style})> _lookIcons() {
  final dir = Directory('../docs/design/looks');
  return {
    for (final f in dir.listSync().whereType<File>())
      if (f.path.endsWith('.json'))
        f.uri.pathSegments.last.replaceAll('.json', ''): () {
          final icons =
              (jsonDecode(f.readAsStringSync())
                      as Map<String, dynamic>)['look']['icons']
                  as Map<String, dynamic>;
          return (set: icons['set'] as String, style: icons['style'] as String);
        }(),
  };
}

/// Icons a subset draws from Tabler instead of its own glyphs.
Set<RdIcon> _fallbacks(String subset) => {
  for (final icon in RdIcon.values)
    if (!iconAsset(subset, icon).startsWith('assets/icons/$subset/')) icon,
};

void main() {
  test('Tabler, the default set, draws the whole vocabulary', () {
    expect(_fallbacks(kDefaultIconSet), isEmpty);
    for (final icon in RdIcon.values) {
      final file = File(iconAsset(kDefaultIconSet, icon));
      expect(file.existsSync(), isTrue, reason: '${file.path} is missing');
      expect(file.readAsStringSync(), contains('<svg'));
    }
    expect(File('assets/icons/tabler/LICENSE').existsSync(), isTrue);
  });

  test('every look draws its own set, with these fallbacks to Tabler', () {
    // (look, bundled subset, the icons it draws from Tabler). The script
    // (tool/icons/extract_icons.py) records why each is missing.
    const table = <(String, String, Set<RdIcon>)>[
      ('frost', 'tabler', {}),
      ('daybreak', 'lucide', {}),
      ('sherbet', 'phosphor-duotone', {}),
      ('beacon', 'phosphor-bold', {}),
      ('folio', 'iconoir', {RdIcon.keyboard}),
      ('marquee', 'remix-line', {}),
      ('gumball', 'remix-fill', {}),
      ('amber', 'pixelarticons', {RdIcon.heart, RdIcon.wifiOff}),
      ('moss', 'ionicons', {RdIcon.keyboard}),
      ('afterglow', 'bootstrap', {}),
      ('lagoon', 'mingcute-line', {}),
      ('mochi', 'mingcute-fill', {}),
      ('graphite', 'carbon', {}),
    ];
    final looks = _lookIcons();
    expect(looks.keys.toSet(), {for (final (look, _, _) in table) look});
    for (final (look, subset, fallbacks) in table) {
      final icons = looks[look]!;
      expect(iconSubset(icons.set, icons.style), subset, reason: look);
      expect(_fallbacks(subset), fallbacks, reason: subset);
    }
    expect(kIconSubsets.keys.toSet(), {
      for (final (_, subset, _) in table) subset,
    });
  });

  test('every bundled glyph is an SVG next to its set\'s licence', () {
    final pubspec = File('pubspec.yaml').readAsStringSync();
    for (final MapEntry(key: subset, value: icons) in kIconSubsets.entries) {
      expect(pubspec, contains('- assets/icons/$subset/'), reason: subset);
      expect(File('assets/icons/$subset/LICENSE').existsSync(), isTrue);
      final files = Directory('assets/icons/$subset')
          .listSync()
          .whereType<File>()
          .map((f) => f.uri.pathSegments.last)
          .where((n) => n.endsWith('.svg'))
          .toSet();
      expect(files, {
        for (final icon in icons) '${icon.name}.svg',
        for (final icon in kIconSoftLayers[subset] ?? const <RdIcon>{})
          '${icon.name}.soft.svg',
      }, reason: subset);
      for (final name in files) {
        final svg = File('assets/icons/$subset/$name').readAsStringSync();
        expect(svg, contains('viewBox'), reason: '$subset/$name');
        // Drawn with a colour filter: no fixed colours, no CSS classes.
        expect(svg, isNot(contains('class=')), reason: '$subset/$name');
        expect(
          RegExp(r'(fill|stroke)="#').hasMatch(svg),
          isFalse,
          reason: '$subset/$name',
        );
      }
    }
  });

  test('unknown sets and styles fall back sensibly', () {
    // (set, style, subset)
    const table = [
      ('phosphor', 'duotone', 'phosphor-duotone'),
      ('phosphor', 'bold', 'phosphor-bold'),
      ('phosphor', 'thin', 'phosphor-duotone'),
      ('remix', 'fill', 'remix-fill'),
      ('lucide', 'filled', 'lucide'),
      ('nonesuch', 'outline', 'tabler'),
    ];
    for (final (set, style, subset) in table) {
      expect(iconSubset(set, style), subset, reason: '$set $style');
    }
  });

  test('two-tone glyphs: a soft layer under the main one', () {
    expect(kIconSoftOpacity, {'phosphor-duotone': 0.2});
    expect(
      iconSoftAsset('phosphor-duotone', RdIcon.home),
      endsWith('.soft.svg'),
    );
    // The filled vocabulary comes from Phosphor's fill weight: one layer.
    expect(iconSoftAsset('phosphor-duotone', RdIcon.heart), isNull);
    expect(iconSoftAsset('phosphor-bold', RdIcon.home), isNull);
    expect(iconSoftAsset('tabler', RdIcon.home), isNull);
  });

  test('the soft layer takes the accent under text colours only', () {
    const c = RdColors(
      brightness: Brightness.light,
      base: Color(0xFFFFFFFF),
      wallpaperTop: Color(0xFFFFFFFF),
      wallpaperBottom: Color(0xFFFFFFFF),
      wallpaperGlows: [],
      focusWash: 0,
      glassFill: Color(0xFFFFFFFF),
      glassFillStrong: Color(0xFFFFFFFF),
      glassRim: Color(0xFFFFFFFF),
      text: Color(0xFF111111),
      textMuted: Color(0xFF555555),
      textFaint: Color(0xFF999999),
      divider: Color(0xFFDDDDDD),
      chip: Color(0xFFEEEEEE),
      scrim: Color(0x80000000),
      success: Color(0xFF00AA00),
      warning: Color(0xFFAA8800),
      danger: Color(0xFFCC0000),
      info: Color(0xFF0000CC),
      accent: LinearGradient(colors: [Color(0xFF88DD22), Color(0xFFFFDD33)]),
      onAccent: Color(0xFF112200),
      focus: LinearGradient(colors: [Color(0xFFFF8800), Color(0xFFFF0088)]),
      focusGlow: Color(0x80FF8800),
      favorite: Color(0xFFCC0000),
      shadow: Color(0x40000000),
      tileBackground: Color(0xFFFFFFFF),
      tileBorder: Color(0xFFDDDDDD),
      onArt: Color(0xFFFFFFFE),
      artScrim: Color(0x80000000),
    );
    final accent = const Color(0xFF88DD22)
        .withValues(alpha: kIconAccentSoftOpacity);
    // (icon colour, soft layer colour)
    final table = [
      (c.text, accent),
      (c.textMuted, accent),
      (c.textFaint, accent),
      (c.onArt, accent),
      (c.danger, c.danger.withValues(alpha: 0.2)),
      (c.onAccent, c.onAccent.withValues(alpha: 0.2)),
    ];
    for (final (tint, soft) in table) {
      expect(iconSoftColor(tint, c, 0.2), soft, reason: '$tint');
    }
  });

  test('vocabulary icons travel as IconData and come back', () {
    // (key, vocabulary icon): the first, two in the middle and the last.
    final table = [
      (RdIcons.home, RdIcon.home),
      (RdIcons.heart, RdIcon.heart),
      (RdIcons.refresh, RdIcon.refresh),
      (RdIcons.menu, RdIcon.menu),
    ];
    for (final (data, icon) in table) {
      expect(rdIconOf(data), icon);
    }
    expect(RdIcon.values.last, RdIcon.menu);
    expect(rdIconOf(Icons.add), isNull, reason: 'Material icons draw as fonts');
  });
}
