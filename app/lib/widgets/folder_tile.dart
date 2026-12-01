import 'package:material_ui/material_ui.dart';

import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'cover_art.dart';
import 'tile_clip.dart';
import 'rd_icon_view.dart';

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
    this.onOptions,
    this.group,
    this.slug,
    this.logoPath,
    this.icon,
    this.radius,
    this.autofocus = false,
  });

  final String navId;
  final String title;
  final String subtitle;
  final Color color;
  final VoidCallback onOpen;

  /// The options menu (X).
  final VoidCallback? onOptions;
  final String? group;

  /// A platform slug draws platform art; otherwise [icon] is used.
  final String? slug;
  final String? logoPath;
  final IconData? icon;

  /// A fixed corner radius; by default the theme's tile shape decides.
  final double? radius;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final outline = tileOutline(
          context,
          constraints.biggest,
          radius: radius,
        );
        return NavFocusable(
          id: navId,
          group: group,
          label: title,
          color: color,
          confirmLabel: 'Open',
          onConfirm: onOpen,
          onOptions: onOptions,
          autofocus: autofocus,
          radius: outline.radius,
          continuous: outline.continuous,
          child: TileClip(
            outline: outline,
            child: _content(context, constraints),
          ),
        );
      },
    );
  }

  Widget _content(BuildContext context, BoxConstraints constraints) {
    final c = context.rd;
    final text = context.text;
    final tight = context.tokens.fonts.displayTight;
    final s = constraints.biggest.shortestSide.isFinite
        ? constraints.biggest.shortestSide
        : 160.0;
    // Larger tiles get larger styles from the type ramp.
    final titleStyle = (s < 140
        ? text.titleSmall
        : s < 220
        ? text.titleMedium
        : text.titleLarge)!;
    final subtitleStyle = (s < 220 ? text.labelMedium : text.labelLarge)!;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (slug != null)
          PlatformArt(slug: slug!, color: color, logoPath: logoPath)
        else
          _SmartArt(color: color, icon: icon ?? RdIcons.folder),
        DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [
                c.artScrim.withValues(alpha: 0),
                c.artScrim.withValues(alpha: 0),
                c.artScrim,
              ],
              stops: const [0, 0.4, 1],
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
                style: titleStyle.copyWith(
                  color: c.onArt,
                  fontFamily: context.tokens.fonts.display,
                  fontSize: titleStyle.fontSize! * tight,
                  height: 1.1,
                ),
              ),
              const SizedBox(height: RdSpace.xxs),
              Text(
                subtitle,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: subtitleStyle.copyWith(
                  color: c.onArt.withValues(alpha: 0.85),
                ),
              ),
            ],
          ),
        ),
      ],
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
            child: RdIconView(
              icon,
              size: s * 0.38,
              color: context.rd.onArt.withValues(alpha: 0.9),
            ),
          ),
        );
      },
    );
  }
}
