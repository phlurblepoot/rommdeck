import 'package:material_ui/material_ui.dart';

import '../src/rust/api/theme.dart';
import 'tokens.dart';

export 'tokens.dart';

FontWeight _weight(int w) =>
    FontWeight.values[((w.clamp(100, 900) ~/ 100) - 1).clamp(0, 8)];

TextStyle _style(TypeStyleToken s, Color color, FontToken? font) => TextStyle(
  fontSize: s.size,
  fontWeight: _weight(s.weight),
  letterSpacing: s.tracking,
  height: s.height,
  color: color,
  fontFamily: font?.family,
  // A variable font's weight is an axis, set from the style's weight.
  fontVariations: font?.variable ?? false
      ? [FontVariation.weight(s.weight.toDouble())]
      : null,
);

/// The type ramp from the typography tokens. Display and headline styles
/// use the look's display font, the rest its body font (07 §7.2); a family
/// RommDeck does not bundle draws with the platform's font.
TextTheme _textTheme(TypographyTokens t, Color color) {
  final d = t.display;
  final b = t.body;
  return TextTheme(
    displayLarge: _style(t.displayLarge, color, d),
    displayMedium: _style(t.displayMedium, color, d),
    displaySmall: _style(t.displaySmall, color, d),
    headlineLarge: _style(t.headlineLarge, color, d),
    headlineMedium: _style(t.headlineMedium, color, d),
    headlineSmall: _style(t.headlineSmall, color, d),
    titleLarge: _style(t.titleLarge, color, b),
    titleMedium: _style(t.titleMedium, color, b),
    titleSmall: _style(t.titleSmall, color, b),
    bodyLarge: _style(t.bodyLarge, color, b),
    bodyMedium: _style(t.bodyMedium, color, b),
    bodySmall: _style(t.bodySmall, color, b),
    labelLarge: _style(t.labelLarge, color, b),
    labelMedium: _style(t.labelMedium, color, b),
    labelSmall: _style(t.labelSmall, color, b),
  );
}

/// Builds the Material theme from one mode's tokens. Material is used for
/// text fields, typography and dialogs' plumbing; RommDeck draws its own
/// surfaces from [RdColors] and [RdTokens], carried as theme extensions.
ThemeData buildTheme(ThemeTokens tokens) {
  final c = RdColors.fromTokens(tokens);
  final r = RdTokens.fromTokens(tokens);
  final accent = c.accentColor;
  final scheme =
      ColorScheme.fromSeed(
        seedColor: accent,
        brightness: c.brightness,
      ).copyWith(
        primary: accent,
        onPrimary: c.onAccent,
        surface: c.base,
        onSurface: c.text,
        error: c.danger,
        shadow: c.shadow,
        scrim: c.scrim,
        outlineVariant: c.divider,
      );
  final base = ThemeData(
    useMaterial3: true,
    fontFamily: tokens.typography.body?.family,
    colorScheme: scheme,
    brightness: c.brightness,
    scaffoldBackgroundColor: c.base,
    splashFactory: NoSplash.splashFactory,
    highlightColor: Colors.transparent,
    hoverColor: Colors.transparent,
    focusColor: Colors.transparent,
  );
  final t = _textTheme(tokens.typography, c.text);
  final field = OutlineInputBorder(
    borderRadius: BorderRadius.circular(r.radii.md),
    borderSide: BorderSide.none,
  );
  return base.copyWith(
    extensions: [c, r],
    textTheme: t.copyWith(bodySmall: t.bodySmall?.copyWith(color: c.textMuted)),
    iconTheme: IconThemeData(color: c.text, size: 22),
    textSelectionTheme: TextSelectionThemeData(
      cursorColor: accent,
      selectionColor: accent.withValues(alpha: 0.3),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: c.chip,
      hintStyle: TextStyle(color: c.textFaint),
      contentPadding: const EdgeInsets.symmetric(
        horizontal: RdSpace.lg,
        vertical: RdSpace.md,
      ),
      border: field,
      enabledBorder: field,
      focusedBorder: field.copyWith(
        borderSide: BorderSide(color: accent, width: 2),
      ),
    ),
  );
}
