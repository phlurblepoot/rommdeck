import 'package:material_ui/material_ui.dart';

import '../core/bridge.dart';
import '../core/format.dart';
import '../theme/tokens.dart';
import 'buttons.dart';
import 'dialogs.dart';
import 'glass.dart';

/// Asks how to resolve a save conflict (design 03 §3.11). Resolves to null
/// when dismissed with Back, which leaves the conflict open.
Future<ConflictChoiceDto?> showConflictDialog(
  BuildContext context,
  ConflictInfo conflict,
) {
  return showRdDialog<ConflictChoiceDto>(
    context,
    scopeId: 'dialog/conflict',
    maxWidth: 760,
    builder: (context, close) =>
        ConflictDialog(conflict: conflict, onChoice: close),
  );
}

/// The conflict prompt: both sides' device, time and session play time, and
/// Keep mine / Use theirs / Keep both, plus "Play without syncing" before a
/// launch. Default focus is "Use theirs" before a launch (you usually played
/// elsewhere last) and "Keep mine" at session end (you just played here).
class ConflictDialog extends StatelessWidget {
  const ConflictDialog({
    super.key,
    required this.conflict,
    required this.onChoice,
  });

  final ConflictInfo conflict;
  final ValueChanged<ConflictChoiceDto> onChoice;

  bool get isPreLaunch => conflict.context == 'pre_launch';

  ConflictChoiceDto get defaultChoice =>
      isPreLaunch || conflict.context == 'background'
      ? ConflictChoiceDto.useTheirs
      : ConflictChoiceDto.keepMine;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final mine = _SideCard(
      title: 'On this device',
      icon: Icons.sports_esports_rounded,
      side: conflict.local,
      fallbackDevice: 'This device',
      button: RdButton(
        id: 'conflict:keepMine',
        label: 'Keep mine',
        icon: Icons.upload_rounded,
        kind: defaultChoice == ConflictChoiceDto.keepMine
            ? RdButtonKind.primary
            : RdButtonKind.secondary,
        autofocus: defaultChoice == ConflictChoiceDto.keepMine,
        expand: true,
        onPressed: () => onChoice(ConflictChoiceDto.keepMine),
      ),
    );
    final theirs = _SideCard(
      title: 'On RomM',
      icon: Icons.cloud_rounded,
      side: conflict.server,
      fallbackDevice: 'Another device',
      button: RdButton(
        id: 'conflict:useTheirs',
        label: 'Use theirs',
        icon: Icons.download_rounded,
        kind: defaultChoice == ConflictChoiceDto.useTheirs
            ? RdButtonKind.primary
            : RdButtonKind.secondary,
        autofocus: defaultChoice == ConflictChoiceDto.useTheirs,
        expand: true,
        onPressed: () => onChoice(ConflictChoiceDto.useTheirs),
      ),
    );
    return RdDialogBody(
      title: 'Save conflict',
      icon: Icons.sync_problem_rounded,
      iconColor: c.warning,
      message:
          '${conflict.gameName} (${conflict.slot}) changed here and on another device since the last sync. '
          'Choose which save to continue from. The other one stays in the save history.',
      content: LayoutBuilder(
        builder: (context, constraints) {
          final wide = constraints.maxWidth > 520;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (wide)
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: mine),
                    const SizedBox(width: RdSpace.lg),
                    Expanded(child: theirs),
                  ],
                )
              else ...[
                mine,
                const SizedBox(height: RdSpace.md),
                theirs,
              ],
              const SizedBox(height: RdSpace.lg),
              Wrap(
                alignment: WrapAlignment.center,
                spacing: RdSpace.md,
                runSpacing: RdSpace.md,
                children: [
                  RdButton(
                    id: 'conflict:keepBoth',
                    label: 'Keep both',
                    icon: Icons.call_split_rounded,
                    onPressed: () => onChoice(ConflictChoiceDto.keepBoth),
                  ),
                  if (isPreLaunch)
                    RdButton(
                      id: 'conflict:playWithoutSync',
                      label: 'Play without syncing',
                      icon: Icons.sync_disabled_rounded,
                      kind: RdButtonKind.ghost,
                      onPressed: () =>
                          onChoice(ConflictChoiceDto.playWithoutSync),
                    ),
                ],
              ),
            ],
          );
        },
      ),
    );
  }
}

class _SideCard extends StatelessWidget {
  const _SideCard({
    required this.title,
    required this.icon,
    required this.side,
    required this.fallbackDevice,
    required this.button,
  });

  final String title;
  final IconData icon;
  final ConflictSide side;
  final String fallbackDevice;
  final Widget button;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return GlassPanel(
      radius: RdRadius.lg,
      strong: true,
      tint: RdAccent.primary,
      padding: const EdgeInsets.all(RdSpace.lg),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(icon, size: 18, color: c.textMuted),
              const SizedBox(width: RdSpace.xs + 2),
              Text(
                title.toUpperCase(),
                style: context.text.labelMedium?.copyWith(
                  color: c.textMuted,
                  letterSpacing: 1,
                ),
              ),
            ],
          ),
          const SizedBox(height: RdSpace.sm),
          Text(side.device ?? fallbackDevice, style: context.text.titleLarge),
          const SizedBox(height: RdSpace.md),
          _Fact(
            icon: Icons.schedule_rounded,
            label: 'Saved',
            value: formatDateTime(side.time),
          ),
          const SizedBox(height: RdSpace.xs),
          _Fact(
            icon: Icons.timer_outlined,
            label: 'Played',
            value: formatPlaytime(side.playtimeMinutes),
          ),
          const SizedBox(height: RdSpace.lg),
          button,
        ],
      ),
    );
  }
}

class _Fact extends StatelessWidget {
  const _Fact({required this.icon, required this.label, required this.value});

  final IconData icon;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return Row(
      children: [
        Icon(icon, size: 16, color: c.textFaint),
        const SizedBox(width: RdSpace.xs + 2),
        Text(
          '$label ',
          style: context.text.bodyMedium?.copyWith(color: c.textMuted),
        ),
        Expanded(
          child: Text(
            value,
            style: context.text.bodyMedium?.copyWith(
              fontWeight: FontWeight.w600,
            ),
            overflow: TextOverflow.ellipsis,
          ),
        ),
      ],
    );
  }
}
