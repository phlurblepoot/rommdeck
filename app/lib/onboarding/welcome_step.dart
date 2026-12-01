import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/appearance.dart';
import '../theme/tokens.dart';
import '../widgets/appearance_controls.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'step_parts.dart';

/// The languages RommDeck ships (design 05 §5.10: English first; the
/// picker is ready for community translations).
const kLanguages = [('en', 'English')];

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
    Widget label(String text) => Padding(
      padding: const EdgeInsets.only(top: RdSpace.lg, bottom: RdSpace.sm),
      child: Text(text, style: context.text.titleSmall),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        const StepTitle(
          'Welcome to RommDeck',
          'Play your RomM library on this device. Your saves, play time and '
              'favourites follow you everywhere you play.',
          icon: RdIcons.gamepad,
        ),
        label('Language'),
        Row(
          children: [
            RdSegmented<String>(
              idPrefix: 'language',
              group: 'welcome-language',
              options: [
                for (final (code, name) in kLanguages)
                  (code, name, RdIcons.tag),
              ],
              selected: 'en',
              onChanged: (_) {},
            ),
            const SizedBox(width: RdSpace.md),
            Flexible(
              child: Text(
                'More languages come with community translations.',
                style: context.text.bodySmall?.copyWith(color: c.textMuted),
              ),
            ),
          ],
        ),
        label('Light or dark'),
        const ThemeModePicker(group: 'welcome-mode'),
        label('Look'),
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
              label: 'Get started',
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
