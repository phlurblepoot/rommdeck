import 'package:flutter/physics.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/bridge.dart' show ButtonHintsPref;
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';

/// The bottom row: button hints in the corners and the tab bar in the middle.
class BottomBar extends ConsumerWidget {
  const BottomBar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final nav = NavRoot.of(context);
    final canPop = ref.watch(shellProvider.select((s) => s.canPop));
    final width = MediaQuery.sizeOf(context).width;
    final compact = width < 1100;
    // Button hints can be turned off (05 §5.1); "contextual" (only the
    // non-obvious ones) arrives with the shell work of Milestone 2.
    final showHints = context.tokens.layout.hints != ButtonHintsPref.off;
    return SizedBox(
      height: 72,
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.xl,
          vertical: RdSpace.md,
        ),
        child: ValueListenableBuilder<NavFocusInfo>(
          valueListenable: nav.focusInfo,
          builder: (context, info, _) {
            return Row(
              children: [
                Expanded(
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: !showHints
                        ? null
                        : FittedBox(
                            fit: BoxFit.scaleDown,
                            child: ButtonHints(
                              hints: [
                                if (canPop)
                                  const ButtonHint(
                                    'B',
                                    'Back',
                                    NavCommand.back,
                                  ),
                                if (info.hasOptions)
                                  const ButtonHint(
                                    'X',
                                    'Options',
                                    NavCommand.options,
                                  ),
                              ],
                              compact: compact,
                            ),
                          ),
                  ),
                ),
                const ShellTabBar(),
                Expanded(
                  child: Align(
                    alignment: Alignment.centerRight,
                    child: !showHints
                        ? null
                        : FittedBox(
                            fit: BoxFit.scaleDown,
                            child: ButtonHints(
                              hints: [
                                const ButtonHint(
                                  'Y',
                                  'Search',
                                  NavCommand.search,
                                ),
                                if (info.confirmLabel != null)
                                  ButtonHint(
                                    'A',
                                    info.confirmLabel!,
                                    NavCommand.confirm,
                                  ),
                              ],
                              compact: compact,
                            ),
                          ),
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

@immutable
class ButtonHint {
  const ButtonHint(this.glyph, this.label, this.command);

  final String glyph;
  final String label;
  final NavCommand command;
}

/// Context-sensitive button hints. Tapping one performs it, so touch and
/// mouse users can use them too.
class ButtonHints extends StatelessWidget {
  const ButtonHints({super.key, required this.hints, this.compact = false});

  final List<ButtonHint> hints;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final nav = NavRoot.of(context);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final h in hints)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: RdSpace.xs),
            child: MouseRegion(
              cursor: SystemMouseCursors.click,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: () => nav.handle(h.command),
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: RdSpace.xs,
                    vertical: RdSpace.xs,
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      ButtonGlyph(h.glyph),
                      if (!compact || h.glyph == 'A' || h.glyph == 'B') ...[
                        const SizedBox(width: RdSpace.xs + 2),
                        ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 140),
                          child: Text(
                            h.label,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: context.text.labelLarge?.copyWith(
                              color: context.rd.text,
                            ),
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// A controller button glyph. RommDeck's own neutral style; glyphs follow the
/// detected controller in Milestone 2.
class ButtonGlyph extends StatelessWidget {
  const ButtonGlyph(this.glyph, {super.key, this.size = 26});

  final String glyph;
  final double size;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final wide = glyph.length > 1;
    return Container(
      height: size,
      constraints: BoxConstraints(minWidth: size),
      padding: EdgeInsets.symmetric(horizontal: wide ? 7 : 0),
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: c.text.withValues(alpha: c.isDark ? 0.9 : 0.85),
        borderRadius: BorderRadius.circular(wide ? context.radii.sm : size / 2),
      ),
      child: Text(
        glyph,
        style: (wide ? context.text.labelSmall : context.text.labelMedium)!
            .copyWith(color: c.base),
      ),
    );
  }
}

/// Home / Library / Downloads / Settings, cycled with LB/RB. The selected
/// pill slides on the snappy spring.
class ShellTabBar extends ConsumerStatefulWidget {
  const ShellTabBar({super.key});

  @override
  ConsumerState<ShellTabBar> createState() => _ShellTabBarState();
}

class _ShellTabBarState extends ConsumerState<ShellTabBar>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pos = AnimationController.unbounded(
    vsync: this,
    value: ref.read(shellProvider).tab.index.toDouble(),
  );

  @override
  void dispose() {
    _pos.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(shellProvider.select((s) => s.tab), (_, tab) {
      final reduce = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
      if (reduce) {
        _pos.value = tab.index.toDouble();
      } else {
        _pos.animateWith(
          SpringSimulation(
            context.motion.snappy,
            _pos.value,
            tab.index.toDouble(),
            _pos.velocity,
          ),
        );
      }
    });
    final current = ref.watch(shellProvider.select((s) => s.tab));
    final compact = MediaQuery.sizeOf(context).width < 1000;
    final itemWidth = compact ? 100.0 : 124.0;
    final shell = ref.read(shellProvider.notifier);
    final c = context.rd;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        _Bumper('LB', onTap: () => shell.cycleTab(-1)),
        const SizedBox(width: RdSpace.sm),
        GlassPanel(
          radius: context.radii.pill,
          padding: const EdgeInsets.all(4),
          child: SizedBox(
            height: 40,
            width: itemWidth * ShellTab.values.length,
            child: Stack(
              children: [
                AnimatedBuilder(
                  animation: _pos,
                  builder: (context, _) => Positioned(
                    left: _pos.value * itemWidth,
                    top: 0,
                    bottom: 0,
                    width: itemWidth,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: context.rd.accent,
                        borderRadius: BorderRadius.circular(context.radii.pill),
                        boxShadow: [
                          BoxShadow(
                            color: context.rd.focusGlow,
                            blurRadius: 14,
                            offset: const Offset(0, 4),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
                Positioned.fill(
                  child: Row(
                    children: [
                      for (final tab in ShellTab.values)
                        SizedBox(
                          width: itemWidth,
                          child: MouseRegion(
                            cursor: SystemMouseCursors.click,
                            child: GestureDetector(
                              behavior: HitTestBehavior.opaque,
                              onTap: () => shell.selectTab(tab),
                              child: Semantics(
                                selected: tab == current,
                                button: true,
                                label: tab.label,
                                child: Row(
                                  mainAxisAlignment: MainAxisAlignment.center,
                                  children: [
                                    RdIconView(
                                      tab.icon,
                                      size: 18,
                                      color: tab == current
                                          ? c.onAccent
                                          : c.textMuted,
                                    ),
                                    const SizedBox(width: 6),
                                    Flexible(
                                      child: Text(
                                        tab.label,
                                        maxLines: 1,
                                        overflow: TextOverflow.fade,
                                        softWrap: false,
                                        style: context.text.labelLarge
                                            ?.copyWith(
                                              color: tab == current
                                                  ? c.onAccent
                                                  : c.textMuted,
                                            ),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(width: RdSpace.sm),
        _Bumper('RB', onTap: () => shell.cycleTab(1)),
      ],
    );
  }
}

class _Bumper extends StatelessWidget {
  const _Bumper(this.label, {required this.onTap});

  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(onTap: onTap, child: ButtonGlyph(label)),
    );
  }
}
