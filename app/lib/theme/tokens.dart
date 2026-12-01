import 'package:material_ui/material_ui.dart';

import '../src/rust/api/theme.dart';

export 'legacy_tokens.dart';

/// RommDeck's design tokens (design 05 §5.7–5.8, 07 §7.2), built from what
/// the Rust core resolved: the chosen theme for one mode, with the user's
/// preferences and performance mode applied (`api::theme::theme_tokens`).
/// The values live in `core/crates/rd-theme/themes/`; nothing visual is
/// decided here.

Color _c(int argb) => Color(argb);

/// Evenly spread stops, top left to bottom right.
LinearGradient _gradient(List<int> colors) {
  final list = colors.isEmpty ? const [0xFF000000] : colors;
  final cs = [for (final v in list) _c(v)];
  return LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: cs.length == 1 ? [cs.first, cs.first] : cs,
  );
}

/// One mode's colours. The field names are the UI's; each comes from a
/// 07 §7.2 colour token.
@immutable
class RdColors extends ThemeExtension<RdColors> {
  const RdColors({
    required this.brightness,
    required this.base,
    required this.wallpaperTop,
    required this.wallpaperBottom,
    required this.wallpaperGlows,
    required this.focusWash,
    required this.glassFill,
    required this.glassFillStrong,
    required this.glassRim,
    required this.text,
    required this.textMuted,
    required this.textFaint,
    required this.divider,
    required this.chip,
    required this.scrim,
    required this.success,
    required this.warning,
    required this.danger,
    required this.info,
    required this.accent,
    required this.onAccent,
    required this.focus,
    required this.focusGlow,
    required this.favorite,
    required this.shadow,
    required this.tileBackground,
    required this.tileBorder,
    required this.onArt,
    required this.artScrim,
  });

  factory RdColors.fromTokens(ThemeTokens t) {
    final c = t.colors;
    final s = t.surface;
    final wallpaper = c.wallpaper.isEmpty ? [c.background] : c.wallpaper;
    return RdColors(
      brightness: t.dark ? Brightness.dark : Brightness.light,
      base: _c(c.background),
      wallpaperTop: _c(wallpaper.first),
      wallpaperBottom: _c(wallpaper.last),
      wallpaperGlows: [for (final g in c.wallpaperGlows) _c(g)],
      focusWash: t.focusWash,
      glassFill: _c(s.fill),
      glassFillStrong: _c(s.fillStrong),
      glassRim: _c(s.rimColor),
      text: _c(c.onSurface),
      textMuted: _c(c.onSurfaceMuted),
      textFaint: _c(c.onSurfaceFaint),
      divider: _c(c.divider),
      chip: _c(c.surfaceVariant),
      scrim: _c(c.scrim),
      success: _c(c.success),
      warning: _c(c.warning),
      danger: _c(c.error),
      info: _c(c.info),
      accent: _gradient(c.accent),
      onAccent: _c(c.onAccent),
      focus: _gradient(t.focus.gradient),
      focusGlow: _c(t.focus.glow),
      favorite: _c(c.favorite),
      shadow: _c(c.shadow),
      tileBackground: _c(c.tileBackground),
      tileBorder: _c(c.tileBorder),
      onArt: _c(c.onArt),
      artScrim: _c(c.artScrim),
    );
  }

  final Brightness brightness;

  /// The window colour under everything (`background`).
  final Color base;
  final Color wallpaperTop;
  final Color wallpaperBottom;

  /// Soft coloured glows on the wallpaper (`wallpaper_glows`).
  final List<Color> wallpaperGlows;

  /// How strongly the focused item's colour washes over the wallpaper.
  final double focusWash;

  /// A panel's fill: translucent glass, or denser in performance mode.
  final Color glassFill;

  /// A denser fill for dialogs and toasts that must stay legible.
  final Color glassFillStrong;

  /// The rim highlight on glass edges, its strength applied.
  final Color glassRim;
  final Color text;
  final Color textMuted;
  final Color textFaint;
  final Color divider;

  /// Neutral fill for chips, idle buttons and wells (`surface_variant`).
  final Color chip;
  final Color scrim;
  final Color success;
  final Color warning;
  final Color danger;
  final Color info;

  /// The accent gradient.
  final LinearGradient accent;

  /// Text and icons on the accent gradient.
  final Color onAccent;

  /// The focus ring's gradient.
  final LinearGradient focus;

  /// The focus glow, its strength applied.
  final Color focusGlow;
  final Color favorite;
  final Color shadow;
  final Color tileBackground;
  final Color tileBorder;

  /// Text and icons over game art.
  final Color onArt;

  /// The shade under text and badges on game art.
  final Color artScrim;

  bool get isDark => brightness == Brightness.dark;

  /// The accent where one colour is needed.
  Color get accentColor => accent.colors.first;

  /// The accent gradient's middle colour (a neutral accent tint).
  Color get accentMid => accent.colors[(accent.colors.length - 1) ~/ 2];

  /// The accent gradient's last colour.
  Color get accentEnd => accent.colors.last;

  @override
  RdColors copyWith() => this;

  @override
  RdColors lerp(RdColors? other, double t) {
    if (other == null) return this;
    Color l(Color a, Color b) => Color.lerp(a, b, t)!;
    List<Color> ls(List<Color> a, List<Color> b) => a.length == b.length
        ? [for (var i = 0; i < a.length; i++) l(a[i], b[i])]
        : (t < 0.5 ? a : b);
    LinearGradient g(LinearGradient a, LinearGradient b) =>
        LinearGradient.lerp(a, b, t)!;
    return RdColors(
      brightness: t < 0.5 ? brightness : other.brightness,
      base: l(base, other.base),
      wallpaperTop: l(wallpaperTop, other.wallpaperTop),
      wallpaperBottom: l(wallpaperBottom, other.wallpaperBottom),
      wallpaperGlows: ls(wallpaperGlows, other.wallpaperGlows),
      focusWash: focusWash + (other.focusWash - focusWash) * t,
      glassFill: l(glassFill, other.glassFill),
      glassFillStrong: l(glassFillStrong, other.glassFillStrong),
      glassRim: l(glassRim, other.glassRim),
      text: l(text, other.text),
      textMuted: l(textMuted, other.textMuted),
      textFaint: l(textFaint, other.textFaint),
      divider: l(divider, other.divider),
      chip: l(chip, other.chip),
      scrim: l(scrim, other.scrim),
      success: l(success, other.success),
      warning: l(warning, other.warning),
      danger: l(danger, other.danger),
      info: l(info, other.info),
      accent: g(accent, other.accent),
      onAccent: l(onAccent, other.onAccent),
      focus: g(focus, other.focus),
      focusGlow: l(focusGlow, other.focusGlow),
      favorite: l(favorite, other.favorite),
      shadow: l(shadow, other.shadow),
      tileBackground: l(tileBackground, other.tileBackground),
      tileBorder: l(tileBorder, other.tileBorder),
      onArt: l(onArt, other.onArt),
      artScrim: l(artScrim, other.artScrim),
    );
  }
}

/// Corner radii (07 §7.2 additions: a scale for controls and cards).
@immutable
class RdRadii {
  const RdRadii({
    required this.xs,
    required this.sm,
    required this.md,
    required this.lg,
    required this.xl,
    required this.pill,
    required this.panel,
  });

  final double xs;
  final double sm;
  final double md;
  final double lg;
  final double xl;

  /// Pills: chips, the tab bar (999 is fully round).
  final double pill;

  /// Glass panels and dialogs (`surface.radius`).
  final double panel;

  /// A fixed tile-like radius for elements that cannot measure themselves.
  /// Tiles take theirs from the theme's tile shape instead: leave
  /// `GameTileCard.radius` and `FolderTile.radius` unset.
  double get tile => lg;
}

/// The panel material as drawn (performance mode already applied).
@immutable
class RdSurface {
  const RdSurface({
    required this.glass,
    required this.blur,
    required this.refraction,
    required this.tintMix,
    required this.rimWidth,
    required this.sheen,
    required this.glassOnTiles,
    required this.shadowBlur,
    required this.shadowOffset,
  });

  /// Glass (blur plus the refraction and rim shader); otherwise solid
  /// translucent panels.
  final bool glass;
  final double blur;
  final double refraction;

  /// How much a panel's own colour mixes into the glass tint.
  final double tintMix;
  final double rimWidth;
  final double sheen;
  final bool glassOnTiles;
  final double shadowBlur;
  final double shadowOffset;
}

/// The focus visuals (05 §5.6).
@immutable
class RdFocus {
  const RdFocus({
    required this.style,
    required this.width,
    required this.gap,
    required this.glowRadius,
    required this.scale,
  });

  final FocusStyleToken style;
  final double width;

  /// Space between the item and the ring.
  final double gap;

  /// The glow's blur radius.
  final double glowRadius;

  /// A focused tile grows to this (05 §5.8: 1.08).
  final double scale;
}

SpringDescription _spring(SpringToken s) => SpringDescription.withDampingRatio(
  mass: 1,
  stiffness: s.frequency * s.frequency,
  ratio: s.damping,
);

/// Motion (05 §5.8): durations and springs with the theme's preset and the
/// global speed already applied.
@immutable
class RdMotionSpec {
  const RdMotionSpec({
    required this.fast,
    required this.medium,
    required this.slow,
    required this.hero,
    required this.focus,
    required this.snappy,
    required this.gentle,
    required this.speed,
    required this.forcedReduce,
  });

  factory RdMotionSpec.fromTokens(MotionTokens m) => RdMotionSpec(
    fast: Duration(milliseconds: m.fastMs),
    medium: Duration(milliseconds: m.mediumMs),
    slow: Duration(milliseconds: m.slowMs),
    hero: Duration(milliseconds: m.heroMs),
    focus: _spring(m.focus),
    snappy: _spring(m.snappy),
    gentle: _spring(m.gentle),
    speed: m.speed,
    forcedReduce: m.reduceMotion,
  );

  /// Cursor moves, small fades.
  final Duration fast;

  /// Panels, menus, tab content.
  final Duration medium;

  /// Page changes.
  final Duration slow;

  /// The hero art crossfade.
  final Duration hero;

  /// The focus scale's spring.
  final SpringDescription focus;

  /// Damping 0.75, ~10 rad/s at 1×: focus, tab bar, screen swap.
  final SpringDescription snappy;

  /// Critically damped: large surfaces.
  final SpringDescription gentle;
  final double speed;

  /// The user's reduce-motion choice; null follows the OS. RommDeckApp
  /// applies it to `MediaQuery.disableAnimations`, which widgets read.
  final bool? forcedReduce;

  /// The easing of tweened (non-spring) motion.
  Curve get curve => Curves.easeOutCubic;
}

@immutable
class RdLayout {
  const RdLayout({
    required this.tileShape,
    required this.tileCorner,
    required this.tileBorderWidth,
    required this.folderColors,
    required this.pageLayouts,
    required this.hints,
    required this.carouselFocusScale,
    required this.tabBarOnTop,
  });

  final TileShapeToken tileShape;

  /// Corner radius as a fraction of one grid cell's side.
  final double tileCorner;

  /// The tile outline's width.
  final double tileBorderWidth;

  /// Smart-folder colours by key ("fav", "recent", "coop", "inst").
  final Map<String, LinearGradient> folderColors;

  /// Squircle tiles have continuous (superellipse) corners.
  bool get continuousCorners => tileShape == TileShapeToken.squircle;

  /// The corner radius of a tile one cell of [cellSide] across. Tiles
  /// spanning several cells keep the one-cell radius.
  double tileRadius(double cellSide) => cellSide * tileCorner;

  /// Each library page's layout: the user's choice, else the theme's.
  final Map<String, String> pageLayouts;
  final ButtonHintsPref hints;
  final double carouselFocusScale;
  final bool tabBarOnTop;

  /// The layout of [page], falling back to its kind ("games/snes" →
  /// "games").
  String? layoutFor(String page) {
    final own = pageLayouts[page];
    if (own != null) return own;
    final slash = page.indexOf('/');
    return slash > 0 ? pageLayouts[page.substring(0, slash)] : null;
  }
}

/// The non-colour tokens of the active theme.
@immutable
class RdTokens extends ThemeExtension<RdTokens> {
  const RdTokens({
    required this.themeId,
    required this.themeName,
    required this.fonts,
    required this.icons,
    required this.radii,
    required this.surface,
    required this.focus,
    required this.motion,
    required this.layout,
    required this.performanceMode,
  });

  factory RdTokens.fromTokens(ThemeTokens t) {
    final s = t.surface;
    return RdTokens(
      themeId: t.themeId,
      themeName: t.themeName,
      fonts: RdType(
        display: t.typography.display?.family,
        body: t.typography.body?.family,
        displayTight: t.typography.displayTight,
      ),
      icons: t.icons,
      radii: RdRadii(
        xs: t.radii.xs,
        sm: t.radii.sm,
        md: t.radii.md,
        lg: t.radii.lg,
        xl: t.radii.xl,
        pill: s.pillRadius,
        panel: s.radius,
      ),
      surface: RdSurface(
        glass: s.material == SurfaceMaterial.glass,
        blur: s.blur,
        refraction: s.refraction,
        tintMix: s.tintMix,
        rimWidth: s.rimWidth,
        sheen: s.sheen,
        glassOnTiles: s.glassOnTiles,
        shadowBlur: s.shadowBlur,
        shadowOffset: s.shadowOffset,
      ),
      focus: RdFocus(
        style: t.focus.style,
        width: t.focus.width,
        gap: t.focus.gap,
        glowRadius: t.focus.glowRadius,
        scale: t.focus.scale,
      ),
      motion: RdMotionSpec.fromTokens(t.motion),
      layout: RdLayout(
        tileShape: t.layout.tileShape,
        tileCorner: t.layout.tileCorner,
        tileBorderWidth: t.layout.tileBorderWidth,
        folderColors: {
          for (final f in t.layout.folderColors) f.key: _gradient(f.colors),
        },
        pageLayouts: {for (final l in t.layout.pageLayouts) l.page: l.layout},
        hints: t.layout.hints,
        carouselFocusScale: t.layout.carouselFocusScale,
        tabBarOnTop: t.layout.tabBarOnTop,
      ),
      performanceMode: t.performanceMode,
    );
  }

  final String themeId;
  final String themeName;

  /// Font families (not `type`: ThemeExtension keys on that).
  final RdType fonts;

  /// The icon set (only Tabler is bundled so far: `RdIcons`).
  final IconTokens icons;
  final RdRadii radii;
  final RdSurface surface;
  final RdFocus focus;
  final RdMotionSpec motion;
  final RdLayout layout;

  /// Solid panels; no tilt or video wallpapers (05 §5.9).
  final bool performanceMode;

  @override
  RdTokens copyWith() => this;

  @override
  RdTokens lerp(RdTokens? other, double t) =>
      other == null || t < 0.5 ? this : other;
}

/// Font families (bundled with the app, see pubspec.yaml).
@immutable
class RdType {
  const RdType({
    required this.display,
    required this.body,
    required this.displayTight,
  });

  final String? display;
  final String? body;

  /// Display text in tight spots is scaled by this (very wide fonts).
  final double displayTight;
}

/// Spacing. A fixed 4-point scale: 07 §7.2 leaves spacing out of themes.
abstract final class RdSpace {
  static const xxs = 2.0;
  static const xs = 4.0;
  static const sm = 8.0;
  static const md = 12.0;
  static const lg = 16.0;
  static const xl = 24.0;
  static const xxl = 32.0;
  static const xxxl = 48.0;
}

extension RdThemeX on BuildContext {
  RdColors get rd => Theme.of(this).extension<RdColors>()!;
  RdTokens get tokens => Theme.of(this).extension<RdTokens>()!;
  RdRadii get radii => tokens.radii;
  RdMotionSpec get motion => tokens.motion;

  /// Reduce motion is on (the user's choice, else the OS's): keep only
  /// crossfades (05 §5.8).
  bool get reduceMotion => MediaQuery.maybeDisableAnimationsOf(this) ?? false;
  TextTheme get text => Theme.of(this).textTheme;
}
