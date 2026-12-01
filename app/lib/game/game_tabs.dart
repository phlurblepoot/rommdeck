import 'package:material_ui/material_ui.dart';

import '../l10n/core_messages.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';

/// The game page's tabs (design 05 §5.4).
enum GameTab {
  info(RdIcons.info),
  saves(RdIcons.save),
  activity(RdIcons.chart),
  media(RdIcons.image);

  const GameTab(this.icon);

  final IconData icon;

  String label(AppLocalizations l) => switch (this) {
    GameTab.info => l.gameTabInfo,
    GameTab.saves => l.gameTabSaves,
    GameTab.activity => l.gameTabActivity,
    GameTab.media => l.gameTabMedia,
  };
}

/// The nav group of the chip row.
const gameTabGroup = 'tabs';

/// Cocoon-style tab chips: the active one grows into a coloured chip.
///
/// LB/RB keep switching the shell's tabs everywhere, so the game page
/// switches its own with the chip row (05 §5.4): moving focus along it with
/// left and right shows each tab as it is reached, and A, a tap or a click
/// shows one too. The Select quick menu lists the tabs as well.
class GameTabBar extends StatelessWidget {
  const GameTabBar({
    super.key,
    required this.tab,
    required this.onChanged,
    this.badges = const {},
  });

  final GameTab tab;
  final ValueChanged<GameTab> onChanged;

  /// A small count or mark shown on a chip (e.g. a conflict on Saves).
  final Map<GameTab, GameTabBadge> badges;

  @override
  Widget build(BuildContext context) {
    // Entering the row from above or below lands on the tab shown, not on
    // whichever chip is nearest (which would switch the tab).
    NavScope.layerOf(context)?.groupMemory[gameTabGroup] = 'tab:${tab.name}';
    return Wrap(
      spacing: RdSpace.sm,
      runSpacing: RdSpace.sm,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        for (final t in GameTab.values)
          _Chip(
            tab: t,
            active: t == tab,
            badge: badges[t],
            onSelected: () => onChanged(t),
          ),
      ],
    );
  }
}

/// A mark on a tab chip.
@immutable
class GameTabBadge {
  const GameTabBadge({this.count, this.alert = false});

  final int? count;

  /// Draw it in the danger colour (an open conflict).
  final bool alert;
}

class _Chip extends StatelessWidget {
  const _Chip({
    required this.tab,
    required this.active,
    required this.onSelected,
    this.badge,
  });

  final GameTab tab;
  final bool active;
  final VoidCallback onSelected;
  final GameTabBadge? badge;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final reduce = context.reduceMotion;
    final height = active ? 48.0 : 40.0;
    final fg = active ? c.onAccent : c.textMuted;
    final radius = pillRadius(context, height);
    // Reduce motion keeps only crossfades: the chip's size snaps and its
    // colour fades.
    final grow = reduce ? Duration.zero : context.motion.medium;
    final b = badge;
    final l = context.l10n;
    final label = tab.label(l);
    return NavFocusable(
      id: 'tab:${tab.name}',
      group: gameTabGroup,
      label: label,
      // A tab: selected when shown, with its mark ("1 conflict").
      semanticLabel: a11yList(l, [
        label,
        if (b?.count != null)
          b!.alert ? l.a11yTabAlerts(b.count!) : '${b.count}',
      ]),
      selected: active,
      confirmLabel: l.hintShow,
      onConfirm: onSelected,
      // Selection follows focus along the row, as on a tab bar.
      onFocusChange: (focused) {
        if (focused && !active) onSelected();
      },
      focusScale: 1.06,
      radius: radius,
      child: Stack(
        children: [
          Positioned.fill(
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: c.chip,
                borderRadius: BorderRadius.circular(radius),
              ),
            ),
          ),
          // The coloured fill crossfades in under the label.
          Positioned.fill(
            child: AnimatedOpacity(
              duration: context.motion.medium,
              opacity: active ? 1 : 0,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: c.accent,
                  borderRadius: BorderRadius.circular(radius),
                  boxShadow: [
                    BoxShadow(
                      color: c.focusGlow,
                      blurRadius: 14,
                      offset: const Offset(0, 5),
                    ),
                  ],
                ),
              ),
            ),
          ),
          AnimatedContainer(
            duration: grow,
            curve: Curves.easeOutBack,
            height: height,
            padding: EdgeInsets.symmetric(
              horizontal: active ? RdSpace.xl : RdSpace.lg,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                RdIconView(tab.icon, size: active ? 21 : 18, color: fg),
                const SizedBox(width: RdSpace.sm),
                AnimatedDefaultTextStyle(
                  duration: grow,
                  style:
                      (active
                              ? context.text.titleMedium
                              : context.text.labelLarge)!
                          .copyWith(color: fg),
                  child: Text(label),
                ),
                if (b != null) ...[
                  const SizedBox(width: RdSpace.sm),
                  _Badge(badge: b, onAccent: active),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge({required this.badge, required this.onAccent});

  final GameTabBadge badge;
  final bool onAccent;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final color = badge.alert ? c.danger : (onAccent ? c.onAccent : c.text);
    final count = badge.count;
    if (count == null) {
      return Container(
        width: 9,
        height: 9,
        decoration: BoxDecoration(shape: BoxShape.circle, color: color),
      );
    }
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 1),
      decoration: BoxDecoration(
        color: badge.alert
            ? c.danger
            : color.withValues(alpha: onAccent ? 0.22 : 0.12),
        borderRadius: BorderRadius.circular(context.radii.pill),
      ),
      child: Text(
        '$count',
        style: context.text.labelMedium?.copyWith(
          color: badge.alert ? c.onAccent : color,
        ),
      ),
    );
  }
}
