import 'package:material_ui/material_ui.dart';

/// RommDeck's default design tokens (design 05 §5.7–5.8).
///
/// These are RommDeck's own colours: a cool "glacier" base with an
/// electric-blue → orchid → coral accent gradient. Themes will override them
/// in Milestone 2; everything visual reads from here.
@immutable
class RdColors extends ThemeExtension<RdColors> {
  const RdColors({
    required this.brightness,
    required this.base,
    required this.wallpaperTop,
    required this.wallpaperBottom,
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
  });

  final Brightness brightness;
  final Color base;
  final Color wallpaperTop;
  final Color wallpaperBottom;

  /// Translucent fill drawn over the backdrop blur of glass panels.
  final Color glassFill;

  /// A denser glass fill for dialogs and toasts that must stay legible.
  final Color glassFillStrong;

  /// The 1 px rim highlight on glass edges.
  final Color glassRim;
  final Color text;
  final Color textMuted;
  final Color textFaint;
  final Color divider;

  /// Neutral fill for chips, idle buttons and wells.
  final Color chip;
  final Color scrim;
  final Color success;
  final Color warning;
  final Color danger;
  final Color info;

  bool get isDark => brightness == Brightness.dark;

  static const light = RdColors(
    brightness: Brightness.light,
    base: Color(0xFFE9EEF8),
    wallpaperTop: Color(0xFFF4F1FF),
    wallpaperBottom: Color(0xFFDDEBFA),
    glassFill: Color(0x8CFFFFFF),
    glassFillStrong: Color(0xE6FBFCFF),
    glassRim: Color(0xB3FFFFFF),
    text: Color(0xFF151A2D),
    textMuted: Color(0xFF545D7A),
    textFaint: Color(0xFF8A92AD),
    divider: Color(0x1F151A2D),
    chip: Color(0x14151A2D),
    scrim: Color(0x66101426),
    success: Color(0xFF16A36A),
    warning: Color(0xFFE08A00),
    danger: Color(0xFFE5484D),
    info: Color(0xFF3D6BFF),
  );

  static const dark = RdColors(
    brightness: Brightness.dark,
    base: Color(0xFF0B0E1C),
    wallpaperTop: Color(0xFF151433),
    wallpaperBottom: Color(0xFF07131F),
    glassFill: Color(0x7A1A2038),
    glassFillStrong: Color(0xEB181D33),
    glassRim: Color(0x24FFFFFF),
    text: Color(0xFFF1F3FF),
    textMuted: Color(0xFFA6AECB),
    textFaint: Color(0xFF6E7694),
    divider: Color(0x1FFFFFFF),
    chip: Color(0x1AFFFFFF),
    scrim: Color(0x99000000),
    success: Color(0xFF3DD68C),
    warning: Color(0xFFFFB224),
    danger: Color(0xFFFF6369),
    info: Color(0xFF7C9CFF),
  );

  @override
  RdColors copyWith() => this;

  @override
  RdColors lerp(RdColors? other, double t) {
    if (other == null) return this;
    Color l(Color a, Color b) => Color.lerp(a, b, t)!;
    return RdColors(
      brightness: t < 0.5 ? brightness : other.brightness,
      base: l(base, other.base),
      wallpaperTop: l(wallpaperTop, other.wallpaperTop),
      wallpaperBottom: l(wallpaperBottom, other.wallpaperBottom),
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
    );
  }
}

/// The accent gradient and focus ring.
abstract final class RdAccent {
  static const blue = Color(0xFF3D6BFF);
  static const orchid = Color(0xFFA95CFF);
  static const coral = Color(0xFFFF6B8B);

  /// The primary accent, used where a single colour is needed.
  static const primary = blue;

  static const gradient = LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: [blue, orchid, coral],
    stops: [0.0, 0.55, 1.0],
  );

  /// The focus ring: a gradient stroke plus a soft glow.
  static const ringWidth = 3.0;
  static const glowBlur = 26.0;
  static Color glow(RdColors c) =>
      c.isDark ? const Color(0x997C6CFF) : const Color(0x664F6BFF);
}

abstract final class RdRadius {
  static const xs = 6.0;
  static const sm = 10.0;
  static const md = 16.0;
  static const lg = 22.0;
  static const xl = 30.0;
  static const pill = 999.0;
}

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

/// Motion tokens from design 05 §5.8.
abstract final class RdMotion {
  static const fast = Duration(milliseconds: 120);
  static const medium = Duration(milliseconds: 220);
  static const slow = Duration(milliseconds: 360);
  static const heroFade = Duration(milliseconds: 400);

  /// Damping ratio 0.75, natural frequency 10 rad/s: peaks near 470 ms with a
  /// slight overshoot. Focus scale, tab bar, screen swap.
  static final snappy = SpringDescription.withDampingRatio(
    mass: 1,
    stiffness: 100,
    ratio: 0.75,
  );

  /// Critically damped. Large surfaces and the reduced-motion fallback.
  static final gentle = SpringDescription.withDampingRatio(
    mass: 1,
    stiffness: 100,
    ratio: 1.0,
  );

  static const curve = Curves.easeOutCubic;

  /// Focused tiles scale to this (design 05 §5.8).
  static const focusScale = 1.08;
}

/// Blur strength for glass surfaces.
abstract final class RdGlass {
  static const blur = 22.0;
  static const blurStrong = 30.0;
}

extension RdThemeX on BuildContext {
  RdColors get rd => Theme.of(this).extension<RdColors>() ?? RdColors.light;
  TextTheme get text => Theme.of(this).textTheme;
}
