import 'package:material_ui/material_ui.dart';

import '../core/config.dart';
import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import 'cover_art.dart';
import 'tile_clip.dart';
import 'rd_icon_view.dart';
import 'word_fit_text.dart';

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
    this.confirmLabel,
    this.onFocusChange,
    this.coverPaths = const [],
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

  /// The (A) hint while focused: "Open" (the default), or Home's edit
  /// action.
  final String? confirmLabel;

  /// Called when the tile gains or loses focus.
  final ValueChanged<bool>? onFocusChange;

  /// Cached covers of games in it: a smart folder or collection fans up
  /// to three of them across its art.
  final List<String> coverPaths;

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
          semanticLabel: a11yList(context.l10n, [title, subtitle]),
          color: color,
          confirmLabel: confirmLabel ?? context.l10n.hintOpen,
          onConfirm: onOpen,
          onOptions: onOptions,
          autofocus: autofocus,
          radius: outline.radius,
          continuous: outline.continuous,
          onFocusChange: onFocusChange,
          // The caption on the art grows to 1.5× at most; the semantics
          // label has all of it (05 §5.10).
          child: TileClip(
            outline: outline,
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: kCaptionTextScale,
              child: _content(context, constraints),
            ),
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
          _SmartArt(
            color: color,
            icon: icon ?? RdIcons.folder,
            coverPaths: coverPaths,
          ),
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
              WordFitText(
                title,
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
  const _SmartArt({
    required this.color,
    required this.icon,
    this.coverPaths = const [],
  });

  final Color color;
  final IconData icon;
  final List<String> coverPaths;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final s = constraints.biggest.shortestSide.isFinite
            ? constraints.biggest.shortestSide
            : 160.0;
        final covers = coverPaths.take(3).toList();
        return DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [lighten(color, 0.3), color, darken(color, 0.15)],
            ),
          ),
          child: covers.isEmpty
              // Top right, like a platform folder's icon, so a two-line
              // caption at large text sizes stays clear of it.
              ? Align(
                  alignment: const Alignment(0.75, -0.75),
                  child: RdIconView(
                    icon,
                    size: s * 0.32,
                    color: context.rd.onArt.withValues(alpha: 0.9),
                  ),
                )
              : Stack(
                  children: [
                    // A fan of covers, the first on top.
                    for (final (i, path) in covers.indexed.toList().reversed)
                      Positioned(
                        right: s * (0.08 + 0.2 * i),
                        top: s * (0.1 + 0.04 * i),
                        width: s * 0.42,
                        height: s * 0.56,
                        child: Transform.rotate(
                          angle: 0.08 * (i - 1),
                          child: ClipRRect(
                            borderRadius: BorderRadius.circular(s * 0.05),
                            child: CoverArt(
                              name: '',
                              color: darken(color, 0.1 * i),
                              coverPath: path,
                              showTitle: false,
                              showGlyph: false,
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
        );
      },
    );
  }
}
