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

/// The SVG asset for [icon] in icon [set]; Tabler when the set does not
/// have it (or is not bundled yet).
String iconAsset(String set, RdIcon icon) {
  final has = kIconSubsets[set]?.contains(icon) ?? false;
  return 'assets/icons/${has ? set : kDefaultIconSet}/${icon.name}.svg';
}

/// The default look's icon set, and every icon's fallback.
const kDefaultIconSet = 'tabler';

/// Draws an icon like [Icon]. A vocabulary icon ([RdIcons]) is drawn from
/// the active look's icon set as an SVG; any other [IconData] (Material
/// icons in code not yet moved to the vocabulary) with its font.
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
    return Semantics(
      label: semanticLabel,
      excludeSemantics: semanticLabel == null,
      child: SizedBox.square(
        dimension: dimension,
        child: SvgPicture.asset(
          iconAsset(context.tokens.icons.set_, glyph),
          width: dimension,
          height: dimension,
          colorFilter: ColorFilter.mode(tint, BlendMode.srcIn),
        ),
      ),
    );
  }
}
