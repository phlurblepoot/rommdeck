import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../theme/appearance.dart';
import '../theme/tokens.dart';
import '../widgets/appearance_controls.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'step_parts.dart';

/// Step 1: language, light or dark, and the look (the built-in themes,
/// applied at once).
class WelcomeStep extends ConsumerWidget {
  const WelcomeStep({super.key, required this.onNext});

  final VoidCallback onNext;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final themes = ref.watch(builtinThemesProvider);
    final selected = ref.watch(appearanceProvider.select((a) => a.prefs.theme));
    final notifier = ref.read(appearanceProvider.notifier);
    final c = context.rd;
    final l = context.l10n;
    Widget label(String text) => Padding(
      padding: const EdgeInsets.only(top: RdSpace.lg, bottom: RdSpace.sm),
      child: Semantics(
        header: true,
        child: Text(text, style: context.text.titleSmall),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        StepTitle(l.welcomeTitle, l.welcomeIntro, icon: RdIcons.gamepad),
        label(l.settingsLanguage),
        // The languages RommDeck has translations for (05 §5.10: English
        // first, community translations later).
        Wrap(
          spacing: RdSpace.md,
          runSpacing: RdSpace.sm,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            const LanguagePicker(group: 'welcome-language'),
            Text(
              l.settingsLanguageNote,
              style: context.text.bodySmall?.copyWith(color: c.textMuted),
            ),
          ],
        ),
        label(l.settingsLightOrDark),
        const ThemeModePicker(group: 'welcome-mode'),
        label(l.settingsLook),
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          clipBehavior: Clip.none,
          child: ThemePicker(
            themes: themes,
            selected: selected,
            onPick: notifier.setTheme,
          ),
        ),
        StepButtons(
          children: [
            RdButton(
              id: 'start',
              label: l.welcomeGetStarted,
              icon: RdIcons.forward,
              kind: RdButtonKind.primary,
              large: true,
              autofocus: true,
              onPressed: onNext,
            ),
          ],
        ),
      ],
    );
  }
}
