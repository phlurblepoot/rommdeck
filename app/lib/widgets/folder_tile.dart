import 'package:material_ui/material_ui.dart';

import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'cover_art.dart';

/// A folder tile (design 05 §5.2): a platform or a smart folder. Shows a
/// colour, an icon and a count, and opens a Library page.
class FolderTile extends StatelessWidget {
  const FolderTile({
    super.key,
    required this.navId,
    required this.title,
    required this.subtitle,
    required this.color,
    required this.onOpen,
    this.group,
    this.slug,
    this.logoPath,
    this.icon,
    this.radius = RdRadius.lg,
    this.autofocus = false,
  });

  final String navId;
  final String title;
  final String subtitle;
  final Color color;
  final VoidCallback onOpen;
  final String? group;

  /// A platform slug draws platform art; otherwise [icon] is used.
  final String? slug;
  final String? logoPath;
  final IconData? icon;
  final double radius;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    return NavFocusable(
      id: navId,
      group: group,
      label: title,
      color: color,
      confirmLabel: 'Open',
      onConfirm: onOpen,
      autofocus: autofocus,
      radius: radius,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(radius),
        child: LayoutBuilder(
          builder: (context, constraints) {
            final s = constraints.biggest.shortestSide.isFinite
                ? constraints.biggest.shortestSide
                : 160.0;
            return Stack(
              fit: StackFit.expand,
              children: [
                if (slug != null)
                  PlatformArt(slug: slug!, color: color, logoPath: logoPath)
                else
                  _SmartArt(color: color, icon: icon ?? Icons.folder_rounded),
                const DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [
                        Color(0x00000000),
                        Color(0x00000000),
                        Color(0x66000000),
                      ],
                      stops: [0, 0.4, 1],
                    ),
                  ),
                ),
                Positioned(
                  left: s * 0.09,
                  right: s * 0.09,
                  bottom: s * 0.08,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        title,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          color: Colors.white,
                          fontWeight: FontWeight.w800,
                          fontSize: (s * 0.098).clamp(14.0, 20.0),
                          height: 1.1,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        subtitle,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          color: Colors.white.withValues(alpha: 0.85),
                          fontWeight: FontWeight.w600,
                          fontSize: (s * 0.08).clamp(11.5, 15.0),
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _SmartArt extends StatelessWidget {
  const _SmartArt({required this.color, required this.icon});

  final Color color;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final s = constraints.biggest.shortestSide.isFinite
            ? constraints.biggest.shortestSide
            : 160.0;
        return DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [lighten(color, 0.3), color, darken(color, 0.15)],
            ),
          ),
          child: Align(
            alignment: const Alignment(0.6, -0.5),
            child: Icon(
              icon,
              size: s * 0.38,
              color: Colors.white.withValues(alpha: 0.9),
            ),
          ),
        );
      },
    );
  }
}
