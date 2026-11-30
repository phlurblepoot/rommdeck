import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../theme/tokens.dart';

Color lighten(Color c, double amount) => Color.lerp(c, Colors.white, amount)!;
Color darken(Color c, double amount) => Color.lerp(c, Colors.black, amount)!;

/// A game's cover. Uses the cached thumbnail when there is one; otherwise a
/// placeholder in the game's colour with a soft gradient and the title.
class CoverArt extends StatelessWidget {
  const CoverArt({
    super.key,
    required this.name,
    required this.color,
    this.coverPath,
    this.platformSlug,
    this.showTitle = true,
    this.showGlyph = true,
    this.titleScale = 1,
  });

  final String name;
  final Color color;
  final String? coverPath;
  final String? platformSlug;
  final bool showTitle;

  /// The faint controller watermark on placeholders.
  final bool showGlyph;
  final double titleScale;

  @override
  Widget build(BuildContext context) {
    final path = coverPath;
    if (path != null) {
      return LayoutBuilder(
        builder: (context, constraints) {
          final dpr = MediaQuery.devicePixelRatioOf(context);
          final width = constraints.maxWidth.isFinite
              ? (constraints.maxWidth * dpr).round()
              : null;
          return Image.file(
            File(path),
            fit: BoxFit.cover,
            cacheWidth: width,
            gaplessPlayback: true,
            errorBuilder: (context, _, _) => _placeholder(context),
          );
        },
      );
    }
    return _placeholder(context);
  }

  Widget _placeholder(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final w = constraints.maxWidth.isFinite ? constraints.maxWidth : 160.0;
        final h = constraints.maxHeight.isFinite ? constraints.maxHeight : w;
        final shortest = w < h ? w : h;
        final titleSize = (shortest * 0.13).clamp(11.0, 30.0) * titleScale;
        return DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [lighten(color, 0.18), color, darken(color, 0.28)],
              stops: const [0, 0.5, 1],
            ),
          ),
          child: Stack(
            fit: StackFit.expand,
            children: [
              // Soft light from the top right.
              const DecoratedBox(
                decoration: BoxDecoration(
                  gradient: RadialGradient(
                    center: Alignment(0.8, -0.9),
                    radius: 1.0,
                    colors: [Color(0x40FFFFFF), Color(0x00FFFFFF)],
                  ),
                ),
              ),
              if (showGlyph)
                Positioned(
                  right: -shortest * 0.12,
                  bottom: -shortest * 0.10,
                  child: Icon(
                    Icons.sports_esports_rounded,
                    size: shortest * 0.62,
                    color: Colors.white.withValues(alpha: 0.12),
                  ),
                ),
              // Legibility shade under the title.
              if (showTitle)
                const DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [
                        Color(0x00000000),
                        Color(0x00000000),
                        Color(0x59000000),
                      ],
                      stops: [0, 0.45, 1],
                    ),
                  ),
                ),
              if (platformSlug != null && shortest > 70)
                Positioned(
                  left: shortest * 0.07,
                  top: shortest * 0.07,
                  child: _Tag(
                    text: platformTag(platformSlug!),
                    size: (shortest * 0.075).clamp(9.0, 14.0),
                  ),
                ),
              if (showTitle)
                Positioned(
                  left: shortest * 0.08,
                  right: shortest * 0.08,
                  bottom: shortest * 0.07,
                  child: Text(
                    name,
                    maxLines: 3,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      color: Colors.white,
                      fontSize: titleSize,
                      height: 1.08,
                      fontWeight: FontWeight.w800,
                      letterSpacing: -0.2,
                      shadows: const [
                        Shadow(
                          color: Color(0x66000000),
                          blurRadius: 8,
                          offset: Offset(0, 1),
                        ),
                      ],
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

class _Tag extends StatelessWidget {
  const _Tag({required this.text, required this.size});

  final String text;
  final double size;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Colors.black.withValues(alpha: 0.22),
        borderRadius: BorderRadius.circular(RdRadius.pill),
      ),
      child: Padding(
        padding: EdgeInsets.symmetric(
          horizontal: size * 0.6,
          vertical: size * 0.2,
        ),
        child: Text(
          text,
          style: TextStyle(
            color: Colors.white,
            fontSize: size,
            fontWeight: FontWeight.w800,
            letterSpacing: 0.6,
          ),
        ),
      ),
    );
  }
}

/// A platform's folder art: its colour, an icon and its short tag.
class PlatformArt extends StatelessWidget {
  const PlatformArt({
    super.key,
    required this.slug,
    required this.color,
    this.logoPath,
  });

  final String slug;
  final Color color;
  final String? logoPath;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final w = constraints.maxWidth.isFinite ? constraints.maxWidth : 160.0;
        final h = constraints.maxHeight.isFinite ? constraints.maxHeight : w;
        final s = w < h ? w : h;
        return DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [lighten(color, 0.25), color, darken(color, 0.2)],
            ),
          ),
          child: Stack(
            fit: StackFit.expand,
            children: [
              Positioned(
                right: -s * 0.18,
                top: -s * 0.18,
                child: Container(
                  width: s * 0.8,
                  height: s * 0.8,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: Colors.white.withValues(alpha: 0.12),
                  ),
                ),
              ),
              Positioned(
                right: s * 0.1,
                top: s * 0.1,
                child: Icon(
                  Icons.folder_rounded,
                  color: Colors.white.withValues(alpha: 0.9),
                  size: s * 0.24,
                ),
              ),
              Positioned(
                left: s * 0.09,
                top: s * 0.07,
                child: logoPath != null
                    ? Image.file(File(logoPath!), height: s * 0.3)
                    : Text(
                        platformTag(slug),
                        style: TextStyle(
                          color: Colors.white.withValues(alpha: 0.92),
                          fontSize: (s * 0.17).clamp(14.0, 44.0),
                          fontWeight: FontWeight.w900,
                          letterSpacing: -0.5,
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
