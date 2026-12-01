import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/rd_icons.dart';
import '../theme/tokens.dart';

export '../theme/rd_icons.dart';

/// The vocabulary icon an [IconData] stands for, if it is one ([RdIcons]).
RdIcon? rdIconOf(IconData? data) {
  if (data == null || data.fontFamily != RdIcons.fontFamily) return null;
  final i = data.codePoint - RdIcons.firstCodePoint;
  return i >= 0 && i < RdIcon.values.length ? RdIcon.values[i] : null;
}

/// The default look's icon set, and every icon's fallback.
const kDefaultIconSet = 'tabler';

/// The bundled subset (`assets/icons/<subset>/`) a look's icon [set] and
/// [style] draw from: that style, else the set's first bundled style, else
/// Tabler.
String iconSubset(String set, String style) {
  final styles = kIconSubsetIds[set];
  if (styles == null || styles.isEmpty) return kDefaultIconSet;
  return styles[style] ?? styles.values.first;
}

/// The SVG asset for [icon] in [subset]; Tabler's when the subset does not
/// have it.
String iconAsset(String subset, RdIcon icon) {
  final has = kIconSubsets[subset]?.contains(icon) ?? false;
  return 'assets/icons/${has ? subset : kDefaultIconSet}/${icon.name}.svg';
}

/// The soft layer of [icon] in a two-tone [subset] ([kIconSoftLayers]),
/// drawn under its main layer; null for a one-colour glyph.
String? iconSoftAsset(String subset, RdIcon icon) =>
    (kIconSoftLayers[subset]?.contains(icon) ?? false)
    ? 'assets/icons/$subset/${icon.name}.soft.svg'
    : null;

/// How strongly a two-tone glyph's soft layer shows the look's accent.
const kIconAccentSoftOpacity = 0.5;

/// The colour of a two-tone glyph's soft layer (design 07 §7.2). Under an
/// icon drawn in one of the look's text colours it is the look's accent, so
/// a two-tone look's icons carry its colour. An icon drawn in any other
/// colour (a status colour, or text on the accent) keeps that colour for
/// both layers, at the set's own soft [opacity].
Color iconSoftColor(Color tint, RdColors c, double opacity) {
  final neutral =
      tint == c.text ||
      tint == c.textMuted ||
      tint == c.textFaint ||
      tint == c.onArt;
  return neutral
      ? c.accentColor.withValues(alpha: kIconAccentSoftOpacity)
      : tint.withValues(alpha: tint.a * opacity);
}

/// Draws an icon like [Icon]. A vocabulary icon ([RdIcons]) is drawn from
/// the active look's icon set as an SVG (only that set's files are ever
/// loaded); any other [IconData] (Material icons in code not yet moved to
/// the vocabulary) with its font.
class RdIconView extends StatelessWidget {
  const RdIconView(
    this.icon, {
    super.key,
    this.size,
    this.color,
    this.semanticLabel,
  });

  final IconData? icon;
  final double? size;
  final Color? color;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final glyph = rdIconOf(icon);
    if (glyph == null) {
      return Icon(icon, size: size, color: color, semanticLabel: semanticLabel);
    }
    final theme = IconTheme.of(context);
    final dimension = size ?? theme.size ?? 24;
    final tint = color ?? theme.color ?? context.rd.text;
    final icons = context.tokens.icons;
    final subset = iconSubset(icons.set_, icons.style);
    Widget layer(String asset, Color color) => SvgPicture.asset(
      asset,
      excludeFromSemantics: true,
      width: dimension,
      height: dimension,
      colorFilter: ColorFilter.mode(color, BlendMode.srcIn),
    );
    final main = layer(iconAsset(subset, glyph), tint);
    final soft = iconSoftAsset(subset, glyph);
    return Semantics(
      label: semanticLabel,
      excludeSemantics: semanticLabel == null,
      child: SizedBox.square(
        dimension: dimension,
        child: soft == null
            ? main
            : Stack(
                children: [
                  layer(
                    soft,
                    iconSoftColor(
                      tint,
                      context.rd,
                      kIconSoftOpacity[subset] ?? 1,
                    ),
                  ),
                  main,
                ],
              ),
      ),
    );
  }
}
