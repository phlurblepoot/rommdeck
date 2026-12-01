import 'package:material_ui/material_ui.dart';

import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';

/// The wallpaper behind the glass. The focused item's colour crossfades in as
/// a large soft glow (design 05 §5.2: hero art crossfade; demo games have no
/// art yet, so their colour stands in).
class ShellBackground extends StatelessWidget {
  const ShellBackground({super.key, this.overrideColor});

  /// A colour that wins over the focus colour (e.g. the open game's).
  final Color? overrideColor;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final nav = NavRoot.of(context);
    return ValueListenableBuilder<NavFocusInfo>(
      valueListenable: nav.focusInfo,
      builder: (context, info, _) {
        final target = overrideColor ?? info.color ?? context.rd.accentMid;
        return TweenAnimationBuilder<Color?>(
          tween: ColorTween(end: target),
          duration: context.motion.hero,
          curve: Curves.easeInOut,
          builder: (context, color, _) =>
              _Paint(colors: c, focus: color ?? target),
        );
      },
    );
  }
}

class _Paint extends StatelessWidget {
  const _Paint({required this.colors, required this.focus});

  final RdColors colors;
  final Color focus;

  @override
  Widget build(BuildContext context) {
    final c = colors;
    // The focused item's colour washes over the wallpaper; the look's two
    // wallpaper glows sit in the corners.
    final glows = c.wallpaperGlows;
    Widget glow(Alignment center, double radius, Color color) => DecoratedBox(
      decoration: BoxDecoration(
        gradient: RadialGradient(
          center: center,
          radius: radius,
          colors: [color, color.withValues(alpha: 0)],
        ),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [c.wallpaperTop, c.wallpaperBottom],
            ),
          ),
        ),
        glow(
          const Alignment(-0.55, -0.6),
          1.1,
          focus.withValues(alpha: c.focusWash),
        ),
        if (glows.isNotEmpty) glow(const Alignment(0.9, 0.95), 0.9, glows[0]),
        if (glows.length > 1) glow(const Alignment(0.75, -1.0), 0.7, glows[1]),
      ],
    );
  }
}
