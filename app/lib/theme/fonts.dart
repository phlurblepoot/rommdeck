import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../src/rust/api/theme.dart';

/// Loads the active look's font families on demand (design 07 §7.2): the
/// fonts are assets, not declared families, so a start-up only reads the
/// two or three families its look uses, and a theme switch loads the new
/// look's before it applies. A family is loaded once per run.
abstract final class ThemeFonts {
  static final Set<String> _loaded = {};
  static final Map<String, Future<void>> _loading = {};

  /// Families loaded so far (tests).
  static Set<String> get loaded => Set.unmodifiable(_loaded);

  /// Loads every family [tokens] draws with. Never throws: a family that
  /// fails to load draws with the platform's font.
  static Future<void> ensure(ThemeTokens tokens, {AssetBundle? bundle}) {
    final t = tokens.typography;
    return ensureFonts([t.display, t.body, t.mono], bundle: bundle);
  }

  /// Loads [fonts]; a missing role or a family that is not bundled (no
  /// `family`) is skipped.
  static Future<void> ensureFonts(
    Iterable<FontToken?> fonts, {
    AssetBundle? bundle,
  }) {
    return Future.wait([
      for (final font in fonts)
        if (font != null && font.family != null)
          _ensure(font, bundle ?? rootBundle),
    ]);
  }

  static Future<void> _ensure(FontToken font, AssetBundle bundle) {
    final family = font.family!;
    if (_loaded.contains(family)) return Future.value();
    return _loading[family] ??= () async {
      try {
        final loader = FontLoader(family);
        for (final file in font.files) {
          loader.addFont(bundle.load(file.asset));
        }
        await loader.load();
        _loaded.add(family);
      } catch (e) {
        debugPrint('RommDeck: could not load the font $family ($e)');
      } finally {
        _loading.remove(family);
      }
    }();
  }
}
