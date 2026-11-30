import 'package:material_ui/material_ui.dart';

import 'tokens.dart';

export 'tokens.dart';

/// Builds the Material theme from RommDeck's tokens. Material is used for text
/// fields, typography and dialogs' plumbing; RommDeck draws its own surfaces.
ThemeData buildTheme(RdColors c) {
  final scheme =
      ColorScheme.fromSeed(
        seedColor: RdAccent.primary,
        brightness: c.brightness,
      ).copyWith(
        primary: RdAccent.primary,
        surface: c.base,
        onSurface: c.text,
        error: c.danger,
      );
  final base = ThemeData(
    useMaterial3: true,
    colorScheme: scheme,
    brightness: c.brightness,
    scaffoldBackgroundColor: c.base,
    splashFactory: NoSplash.splashFactory,
    highlightColor: Colors.transparent,
    hoverColor: Colors.transparent,
    focusColor: Colors.transparent,
  );
  final t = base.textTheme.apply(bodyColor: c.text, displayColor: c.text);
  return base.copyWith(
    extensions: [c],
    textTheme: t.copyWith(
      displaySmall: t.displaySmall?.copyWith(
        fontWeight: FontWeight.w800,
        letterSpacing: -0.5,
      ),
      headlineMedium: t.headlineMedium?.copyWith(
        fontWeight: FontWeight.w800,
        letterSpacing: -0.4,
      ),
      headlineSmall: t.headlineSmall?.copyWith(
        fontWeight: FontWeight.w700,
        letterSpacing: -0.2,
      ),
      titleLarge: t.titleLarge?.copyWith(fontWeight: FontWeight.w700),
      titleMedium: t.titleMedium?.copyWith(fontWeight: FontWeight.w700),
      titleSmall: t.titleSmall?.copyWith(fontWeight: FontWeight.w600),
      labelLarge: t.labelLarge?.copyWith(fontWeight: FontWeight.w700),
      bodyMedium: t.bodyMedium?.copyWith(height: 1.4),
      bodySmall: t.bodySmall?.copyWith(color: c.textMuted),
    ),
    iconTheme: IconThemeData(color: c.text, size: 22),
    textSelectionTheme: TextSelectionThemeData(
      cursorColor: RdAccent.primary,
      selectionColor: RdAccent.primary.withValues(alpha: 0.3),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: c.chip,
      hintStyle: TextStyle(color: c.textFaint),
      contentPadding: const EdgeInsets.symmetric(
        horizontal: RdSpace.lg,
        vertical: RdSpace.md,
      ),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(RdRadius.md),
        borderSide: BorderSide.none,
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(RdRadius.md),
        borderSide: BorderSide.none,
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(RdRadius.md),
        borderSide: const BorderSide(color: RdAccent.primary, width: 2),
      ),
    ),
  );
}
