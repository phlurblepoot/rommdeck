import 'package:material_ui/material_ui.dart';

import '../core/bridge.dart';
import '../core/format.dart';
import '../l10n/l10n.dart';
import '../theme/tokens.dart';
import 'buttons.dart';
import 'dialogs.dart';
import 'glass.dart';
import 'rd_icon_view.dart';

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
    final l = context.l10n;
    final mine = _SideCard(
      title: l.conflictOnThisDevice,
      icon: RdIcons.gamepad,
      side: conflict.local,
      fallbackDevice: l.conflictThisDevice,
      button: RdButton(
        id: 'conflict:keepMine',
        label: l.conflictKeepMine,
        icon: RdIcons.upload,
        kind: defaultChoice == ConflictChoiceDto.keepMine
            ? RdButtonKind.primary
            : RdButtonKind.secondary,
        autofocus: defaultChoice == ConflictChoiceDto.keepMine,
        expand: true,
        onPressed: () => onChoice(ConflictChoiceDto.keepMine),
      ),
    );
    final theirs = _SideCard(
      title: l.conflictOnRomm,
      icon: RdIcons.cloud,
      side: conflict.server,
      fallbackDevice: l.conflictAnotherDevice,
      button: RdButton(
        id: 'conflict:useTheirs',
        label: l.conflictUseTheirs,
        icon: RdIcons.download,
        kind: defaultChoice == ConflictChoiceDto.useTheirs
            ? RdButtonKind.primary
            : RdButtonKind.secondary,
        autofocus: defaultChoice == ConflictChoiceDto.useTheirs,
        expand: true,
        onPressed: () => onChoice(ConflictChoiceDto.useTheirs),
      ),
    );
    return RdDialogBody(
      title: l.conflictTitle,
      icon: RdIcons.syncProblem,
      iconColor: c.warning,
      message: l.conflictMessage(conflict.gameName, conflict.slot),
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
                    label: l.conflictKeepBoth,
                    icon: RdIcons.split,
                    onPressed: () => onChoice(ConflictChoiceDto.keepBoth),
                  ),
                  if (isPreLaunch)
                    RdButton(
                      id: 'conflict:playWithoutSync',
                      label: l.conflictPlayWithoutSync,
                      icon: RdIcons.syncOff,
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
      radius: context.radii.lg,
      strong: true,
      tint: context.rd.accentColor,
      padding: const EdgeInsets.all(RdSpace.lg),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              RdIconView(icon, size: 18, color: c.textMuted),
              const SizedBox(width: RdSpace.xs + 2),
              Text(
                title.toUpperCase(),
                semanticsLabel: title,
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
            icon: RdIcons.clock,
            label: context.l10n.conflictSaved,
            value: formatDateTime(context.l10n, side.time),
          ),
          const SizedBox(height: RdSpace.xs),
          _Fact(
            icon: RdIcons.timer,
            label: context.l10n.conflictPlayed,
            value: formatPlaytime(context.l10n, side.playtimeMinutes),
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
    return MergeSemantics(
      child: Row(
        children: [
          RdIconView(icon, size: 16, color: c.textFaint),
          const SizedBox(width: RdSpace.xs + 2),
          Text(
            label,
            style: context.text.bodyMedium?.copyWith(color: c.textMuted),
          ),
          const SizedBox(width: RdSpace.xs),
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
      ),
    );
  }
}
