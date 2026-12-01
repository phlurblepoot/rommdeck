import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';
import '../widgets/cover_art.dart';

/// The launch animation (design 05 §5.8): the game's cover grows from where
/// it sits to fill the screen and fades, as the emulator comes up. With
/// reduce motion on it only fades, in place. It draws in the root overlay
/// and removes itself; nothing waits for it.
void playLaunchAnimation(
  BuildContext context, {
  required GlobalKey from,
  required String name,
  required Color color,
  String? coverPath,
  String? platformSlug,
}) {
  final overlay = Overlay.maybeOf(context, rootOverlay: true);
  final box = from.currentContext?.findRenderObject();
  if (overlay == null || box is! RenderBox || !box.attached || !box.hasSize) {
    return;
  }
  final overlayBox = overlay.context.findRenderObject();
  if (overlayBox is! RenderBox) return;
  final start = box.localToGlobal(Offset.zero, ancestor: overlayBox) & box.size;
  final reduce = context.reduceMotion;
  final radius = context.radii.lg;
  final duration = context.motion.slow * 2;
  late final OverlayEntry entry;
  entry = OverlayEntry(
    builder: (context) => _LaunchOverlay(
      start: start,
      reduce: reduce,
      radius: radius,
      duration: duration,
      onDone: () {
        if (entry.mounted) entry.remove();
      },
      child: CoverArt(
        name: name,
        color: color,
        coverPath: coverPath,
        platformSlug: platformSlug,
        showTitle: false,
      ),
    ),
  );
  overlay.insert(entry);
}

class _LaunchOverlay extends StatefulWidget {
  const _LaunchOverlay({
    required this.start,
    required this.reduce,
    required this.radius,
    required this.duration,
    required this.onDone,
    required this.child,
  });

  final Rect start;
  final bool reduce;
  final double radius;
  final Duration duration;
  final VoidCallback onDone;
  final Widget child;

  @override
  State<_LaunchOverlay> createState() => _LaunchOverlayState();
}

class _LaunchOverlayState extends State<_LaunchOverlay>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: widget.duration,
  );

  @override
  void initState() {
    super.initState();
    _c.forward().whenComplete(widget.onDone);
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return IgnorePointer(
      child: LayoutBuilder(
        builder: (context, constraints) {
          final screen = Offset.zero & constraints.biggest;
          return AnimatedBuilder(
            animation: _c,
            builder: (context, child) {
              final t = _c.value;
              if (widget.reduce) {
                // Only a crossfade: the cover shows in place and fades.
                final opacity = t < 0.3 ? t / 0.3 : 1 - (t - 0.3) / 0.7;
                return Stack(
                  children: [
                    Positioned.fromRect(
                      rect: widget.start,
                      child: Opacity(
                        opacity: opacity.clamp(0.0, 1.0),
                        child: child,
                      ),
                    ),
                  ],
                );
              }
              final grow = Curves.easeInOutCubic.transform(
                (t / 0.7).clamp(0.0, 1.0),
              );
              final fade = t < 0.6 ? 1.0 : 1 - (t - 0.6) / 0.4;
              final rect = Rect.lerp(widget.start, screen, grow)!;
              return Stack(
                children: [
                  Positioned.fromRect(
                    rect: rect,
                    child: Opacity(
                      opacity: fade.clamp(0.0, 1.0),
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(
                          widget.radius * (1 - grow),
                        ),
                        child: child,
                      ),
                    ),
                  ),
                ],
              );
            },
            // Drawn at the cover's own size and scaled, so the art is
            // decoded once rather than at every frame's size.
            child: FittedBox(
              fit: BoxFit.cover,
              clipBehavior: Clip.hardEdge,
              child: SizedBox.fromSize(
                size: widget.start.size,
                child: widget.child,
              ),
            ),
          );
        },
      ),
    );
  }
}
