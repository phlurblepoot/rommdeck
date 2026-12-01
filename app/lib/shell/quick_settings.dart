import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app/routes.dart';
import '../core/providers.dart';
import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/appearance.dart';
import '../theme/tokens.dart';
import '../widgets/appearance_controls.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'panels.dart';

/// RT: Quick Settings (design 05 §5.1): light or dark, the look, reduce
/// motion and performance mode, applied at once. Screen swap and display
/// profiles join with multiple displays (M3); volume and brightness where
/// the OS allows are not offered yet.
Future<Object?> showQuickSettings(BuildContext context) => showShellPanel(
  context,
  scopeId: 'panel/quick-settings',
  side: PanelSide.right,
  title: context.l10n.quickSettingsTitle,
  icon: RdIcons.tune,
  builder: (context, close) => QuickSettingsPanel(close: close),
);

class QuickSettingsPanel extends ConsumerWidget {
  const QuickSettingsPanel({super.key, required this.close});

  final void Function([Object? result]) close;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final prefs = ref.watch(appearanceProvider.select((a) => a.prefs));
    final notifier = ref.read(appearanceProvider.notifier);
    final themes = ref.watch(builtinThemesProvider);
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PanelSection(
          first: true,
          title: l.settingsLightOrDark,
          children: const [_Fit(ThemeModePicker(group: 'qs:mode'))],
        ),
        PanelSection(
          title: l.settingsLook,
          trailing: themes
              .where((t) => t.id == prefs.theme)
              .map((t) => t.name)
              .firstOrNull,
          children: [
            Wrap(
              spacing: RdSpace.sm,
              runSpacing: RdSpace.sm,
              children: [
                for (final t in themes)
                  _LookChip(
                    theme: t,
                    selected: t.id == prefs.theme,
                    onPick: () => notifier.setTheme(t.id),
                  ),
              ],
            ),
          ],
        ),
        PanelSection(
          title: l.settingsReduceMotion,
          children: [
            _Fit(
              RdSegmented<ReduceMotionPref>(
                idPrefix: 'qs:reduce',
                group: 'qs:reduce',
                options: [
                  (ReduceMotionPref.system, l.optionSystem, RdIcons.devices),
                  (ReduceMotionPref.on_, l.optionOn, RdIcons.accessibility),
                  (ReduceMotionPref.off, l.optionOff, RdIcons.close),
                ],
                selected: prefs.reduceMotion,
                onChanged: notifier.setReduceMotion,
              ),
            ),
          ],
        ),
        PanelSection(
          title: l.settingsPerformanceMode,
          children: [
            _Fit(
              RdSegmented<PerformanceModePref>(
                idPrefix: 'qs:performance',
                group: 'qs:performance',
                options: [
                  (PerformanceModePref.auto, l.optionAuto, RdIcons.sparkles),
                  (PerformanceModePref.on_, l.optionOn, RdIcons.bolt),
                  (PerformanceModePref.off, l.optionOff, RdIcons.layers),
                ],
                selected: prefs.performanceMode,
                onChanged: notifier.setPerformanceMode,
              ),
            ),
          ],
        ),
        const SizedBox(height: RdSpace.lg),
        PanelButton(
          id: 'qs:all',
          label: l.quickSettingsAll,
          icon: RdIcons.settings,
          onPressed: () {
            close();
            ref.read(shellProvider.notifier).selectTab(ShellTab.settings);
          },
        ),
      ],
    );
  }
}

class _Fit extends StatelessWidget {
  const _Fit(this.child);

  final Widget child;

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.centerLeft,
    child: FittedBox(fit: BoxFit.scaleDown, child: child),
  );
}

/// A built-in look as a chip: its accent and name.
class _LookChip extends StatelessWidget {
  const _LookChip({
    required this.theme,
    required this.selected,
    required this.onPick,
  });

  final ThemeInfo theme;
  final bool selected;
  final VoidCallback onPick;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final swatch = c.isDark ? theme.dark : theme.light;
    final accent = swatch.accent.isEmpty
        ? c.accent.colors
        : [for (final v in swatch.accent) Color(v)];
    final fg = selected ? c.onAccent : c.text;
    return NavFocusable(
      id: 'qs:look:${theme.id}',
      group: 'qs:looks',
      label: theme.name,
      selected: selected,
      confirmLabel: selected ? null : context.l10n.hintUse,
      onConfirm: selected ? null : onPick,
      focusScale: 1.06,
      radius: pillRadius(context, 40),
      child: AnimatedContainer(
        duration: context.motion.fast,
        constraints: const BoxConstraints(minHeight: 40),
        padding: const EdgeInsets.symmetric(horizontal: RdSpace.md),
        decoration: BoxDecoration(
          color: selected ? null : c.chip,
          gradient: selected ? c.accent : null,
          borderRadius: BorderRadius.circular(pillRadius(context, 40)),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 18,
              height: 18,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                gradient: LinearGradient(
                  colors: accent.length > 1 ? accent : [...accent, ...accent],
                ),
                border: Border.all(color: c.glassRim),
              ),
            ),
            const SizedBox(width: RdSpace.sm),
            Text(
              theme.name,
              style: context.text.labelLarge?.copyWith(color: fg),
            ),
          ],
        ),
      ),
    );
  }
}
