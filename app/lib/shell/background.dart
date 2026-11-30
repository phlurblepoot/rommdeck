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
        final target = overrideColor ?? info.color ?? RdAccent.orchid;
        return TweenAnimationBuilder<Color?>(
          tween: ColorTween(end: target),
          duration: RdMotion.heroFade,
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
    final glow = c.isDark ? 0.55 : 0.42;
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
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: RadialGradient(
              center: const Alignment(-0.55, -0.6),
              radius: 1.1,
              colors: [
                focus.withValues(alpha: glow),
                focus.withValues(alpha: 0),
              ],
            ),
          ),
        ),
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: RadialGradient(
              center: const Alignment(0.9, 0.95),
              radius: 0.9,
              colors: [
                RdAccent.blue.withValues(alpha: c.isDark ? 0.30 : 0.22),
                RdAccent.blue.withValues(alpha: 0),
              ],
            ),
          ),
        ),
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: RadialGradient(
              center: const Alignment(0.75, -1.0),
              radius: 0.7,
              colors: [
                RdAccent.coral.withValues(alpha: c.isDark ? 0.18 : 0.16),
                RdAccent.coral.withValues(alpha: 0),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
