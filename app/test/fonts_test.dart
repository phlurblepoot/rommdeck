import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/src/rust/api/theme.dart';
import 'package:rommdeck/theme/fonts.dart';

/// The families bundled with the app (core/crates/rd-theme/themes/fonts.json).
final Map<String, dynamic> _bundled =
    (jsonDecode(
          File('../core/crates/rd-theme/themes/fonts.json').readAsStringSync(),
        ) as Map<String, dynamic>)['families']
        as Map<String, dynamic>;

/// The display and body families each look names (docs/design/looks).
Map<String, (String, String)> _lookFamilies() {
  final dir = Directory('../docs/design/looks');
  return {
    for (final f in dir.listSync().whereType<File>())
      if (f.path.endsWith('.json'))
        f.uri.pathSegments.last.replaceAll('.json', ''): () {
          final ty =
              (jsonDecode(f.readAsStringSync())
                      as Map<String, dynamic>)['look']['typography']
                  as Map<String, dynamic>;
          String family(String role) =>
              (ty[role] as Map<String, dynamic>)['family'] as String;
          return (family('display'), family('body'));
        }(),
  };
}

/// A family as the core resolves it: its bundled files.
FontToken _token(String family) {
  final info = _bundled[family] as Map<String, dynamic>;
  return FontToken(
    requested: family,
    family: family,
    files: [
      for (final f in info['files'] as List<dynamic>)
        FontFileToken(
          asset: (f as Map<String, dynamic>)['asset'] as String,
          weight: f['weight'] as int?,
        ),
    ],
    variable: info['axis'] != null,
  );
}

/// The app's assets, read from the source tree.
class _FileBundle extends CachingAssetBundle {
  @override
  Future<ByteData> load(String key) async =>
      ByteData.sublistView(await File(key).readAsBytes());
}

/// How wide [text] draws in [family] (the test font if it is not loaded).
double _width(String family, String text) {
  final painter = TextPainter(
    text: TextSpan(
      text: text,
      style: TextStyle(fontFamily: family, fontSize: 20),
    ),
    textDirection: TextDirection.ltr,
  )..layout();
  return painter.width;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('every look\'s fonts are bundled, unmodified, with their licence', () {
    final pubspec = File('pubspec.yaml').readAsStringSync();
    final looks = _lookFamilies();
    expect(looks, hasLength(13));
    for (final MapEntry(key: look, value: (display, body)) in looks.entries) {
      for (final family in [display, body]) {
        expect(_bundled, contains(family), reason: '$look: $family');
        for (final file in _token(family).files) {
          final f = File(file.asset);
          expect(f.existsSync(), isTrue, reason: '${file.asset} is missing');
          // A TrueType font: the sfnt version 1.0.
          expect(f.readAsBytesSync().take(4), [0, 1, 0, 0], reason: f.path);
          final folder = f.parent.path;
          expect(File('$folder/OFL.txt').existsSync(), isTrue, reason: folder);
          expect(pubspec, contains('- $folder/'), reason: folder);
        }
      }
    }
  });

  test('a look\'s fonts load on their own and draw', () async {
    final looks = _lookFamilies();
    final bundle = _FileBundle();
    const sample = 'RommDeck 2026';
    // Before a family loads, text in it draws with the test font.
    final testFont = _width('Lexend', sample);
    var first = true;
    for (final MapEntry(key: look, value: (display, body)) in looks.entries) {
      await ThemeFonts.ensureFonts([
        _token(display),
        _token(body),
      ], bundle: bundle);
      if (first) {
        // Only the active look's families load, not every bundled one.
        expect(ThemeFonts.loaded, {display, body}, reason: look);
        first = false;
      }
      expect(ThemeFonts.loaded, containsAll([display, body]), reason: look);
      for (final family in [display, body]) {
        expect(
          _width(family, sample),
          isNot(testFont),
          reason: '$look: $family does not draw',
        );
      }
    }
    expect(ThemeFonts.loaded, hasLength(_bundled.length));
  });
}
