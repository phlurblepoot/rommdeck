import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../theme/appearance.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/rd_icon_view.dart';
import 'ui_sounds.dart';

/// Settings → Sound and music (design 05 §5.5): UI sounds on or off and
/// their volume. Sounds are off on a new install, so a first run is quiet;
/// onboarding will offer them too. Music comes with theme packs (M5).
class SoundSettings extends ConsumerWidget {
  const SoundSettings({super.key});

  /// The volume steps offered, as fractions of full volume.
  static const volumes = [0.2, 0.4, 0.6, 0.8, 1.0];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final prefs = ref.watch(appearanceProvider.select((a) => a.prefs));
    final notifier = ref.read(appearanceProvider.notifier);
    final volume = volumes.reduce(
      (x, y) => (x - prefs.soundVolume).abs() <= (y - prefs.soundVolume).abs()
          ? x
          : y,
    );
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _Row(
          title: l.soundInterface,
          note: l.soundInterfaceNote,
          child: RdSegmented<bool>(
            idPrefix: 'sounds',
            options: [
              (false, l.optionOff, RdIcons.close),
              (true, l.optionOn, RdIcons.check),
            ],
            selected: prefs.sounds,
            onChanged: notifier.setSounds,
          ),
        ),
        if (prefs.sounds) ...[
          _Row(
            title: l.soundVolume,
            child: RdSegmented<double>(
              idPrefix: 'sound-volume',
              options: [
                for (final v in volumes)
                  (v, l.batteryPercent((v * 100).round()), RdIcons.speed),
              ],
              selected: volume,
              onChanged: notifier.setSoundVolume,
            ),
          ),
          _Row(
            title: l.soundTryIt,
            note: l.soundTryItNote,
            child: RdButton(
              id: 'sound-sample',
              label: l.soundPlayASound,
              icon: RdIcons.play,
              onPressed: () =>
                  ref.read(uiSoundsProvider).play(UiSound.downloadDone),
            ),
          ),
        ],
        Text(
          l.soundMusicNote,
          style: context.text.bodySmall?.copyWith(color: context.rd.textFaint),
        ),
      ],
    );
  }
}

class _Row extends StatelessWidget {
  const _Row({required this.title, required this.child, this.note});

  final String title;
  final String? note;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.lg),
      child: Wrap(
        spacing: RdSpace.lg,
        runSpacing: RdSpace.sm,
        crossAxisAlignment: WrapCrossAlignment.center,
        alignment: WrapAlignment.spaceBetween,
        children: [
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 200, maxWidth: 420),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(title, style: context.text.titleMedium),
                if (note != null)
                  Text(
                    note!,
                    style: context.text.bodySmall?.copyWith(color: c.textMuted),
                  ),
              ],
            ),
          ),
          FittedBox(fit: BoxFit.scaleDown, child: child),
        ],
      ),
    );
  }
}
