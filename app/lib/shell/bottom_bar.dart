import 'package:flutter/physics.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';
import 'glyphs.dart';
import 'quick_menu.dart';
import 'shell_state.dart';

/// The bottom row: button hints in the corners and the tab bar in the middle
/// (design 05 §5.1).
///
/// Hints follow the focused item (Back, Options, Search and what Confirm
/// does), plus any a page adds ([ShellHintScope]), and Select when the page
/// on screen offers a quick menu (unless the page names its own Select
/// hint, as search's "Filters" does). The core decides which
/// show (`visible_hints`): all of them, only the non-obvious ones
/// (contextual), or none; and which glyph each draws, for the controller in
/// use with the Nintendo layout applied.
class BottomBar extends ConsumerWidget {
  const BottomBar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final nav = NavRoot.of(context);
    final canPop = ref.watch(shellProvider.select((s) => s.canPop));
    final extra = ref.watch(shellHintsProvider);
    final quickMenu = ref.watch(quickMenuAvailableProvider);
    final pageNamesSelect = extra.values.any(
      (hints) => hints.any((h) => h.command == NavCommand.select),
    );
    final width = MediaQuery.sizeOf(context).width;
    final compact = width < 1100;
    final mode = context.tokens.layout.hints;
    final bridge = ref.watch(bridgeProvider);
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
            final left = [
              if (canPop || info.modal)
                ButtonHint(NavCommand.back, info.modal ? 'Close' : 'Back'),
              if (info.hasOptions)
                const ButtonHint(NavCommand.options, 'Options'),
              if (!info.modal) ...[
                for (final hints in extra.values) ...hints.map(_fromShell),
                if (quickMenu && !pageNamesSelect)
                  const ButtonHint(NavCommand.select, 'Quick menu'),
              ],
            ];
            final right = [
              if (!info.modal) const ButtonHint(NavCommand.search, 'Search'),
              if (info.confirmLabel != null)
                ButtonHint(NavCommand.confirm, info.confirmLabel!),
            ];
            List<ButtonHint> shown(List<ButtonHint> offered) {
              if (offered.isEmpty) return offered;
              final visible = bridge.visibleHints(mode, [
                for (final h in offered) navActionFor(h.command),
              ]).toSet();
              return [
                for (final h in offered)
                  if (visible.contains(navActionFor(h.command))) h,
              ];
            }

            Widget corner(List<ButtonHint> hints, Alignment alignment) =>
                Expanded(
                  child: Align(
                    alignment: alignment,
                    child: hints.isEmpty
                        ? null
                        : FittedBox(
                            fit: BoxFit.scaleDown,
                            child: ButtonHints(hints: hints, compact: compact),
                          ),
                  ),
                );

            return Row(
              children: [
                corner(shown(left), Alignment.centerLeft),
                const ShellTabBar(),
                corner(shown(right), Alignment.centerRight),
              ],
            );
          },
        ),
      ),
    );
  }

  static ButtonHint _fromShell(ShellHint h) => ButtonHint(h.command, h.label);
}

@immutable
class ButtonHint {
  const ButtonHint(this.command, this.label);

  final NavCommand command;
  final String label;
}

/// Button hints: the glyph of the controller in use and what it does.
/// Tapping one performs it, so touch and mouse users can use them too.
class ButtonHints extends StatelessWidget {
  const ButtonHints({super.key, required this.hints, this.compact = false});

  final List<ButtonHint> hints;

  /// Narrow screens: only Confirm and Back keep their labels.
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
                child: Semantics(
                  button: true,
                  label: h.label,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: RdSpace.xs,
                      vertical: RdSpace.xs,
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        CommandGlyph(h.command),
                        if (!compact ||
                            h.command == NavCommand.confirm ||
                            h.command == NavCommand.back) ...[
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
          ),
      ],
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
        _Bumper(NavCommand.tabPrev, onTap: () => shell.cycleTab(-1)),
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
        _Bumper(NavCommand.tabNext, onTap: () => shell.cycleTab(1)),
      ],
    );
  }
}

class _Bumper extends StatelessWidget {
  const _Bumper(this.command, {required this.onTap});

  final NavCommand command;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(onTap: onTap, child: CommandGlyph(command)),
    );
  }
}
