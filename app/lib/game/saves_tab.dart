import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../library/library_widgets.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/game_actions.dart';
import '../widgets/page_states.dart';
import '../widgets/rd_icon_view.dart';
import '../widgets/section.dart';
import 'game_format.dart';
import 'game_providers.dart';
import 'save_actions.dart';

/// The Saves tab (design 05 §5.4, 03 §3.6): open conflicts first, then each
/// slot with its sync status and its history, newest first: when, which
/// device, how, how big, and why the vault keeps it. A (or a tap) on a
/// version opens its menu: restore, pin, export.
class GameSavesTab extends ConsumerWidget {
  const GameSavesTab({super.key, required this.gameId});

  final int gameId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final history = ref.watch(saveHistoryProvider(gameId));
    return history.when(
      skipLoadingOnRefresh: true,
      loading: () => const Padding(
        padding: EdgeInsets.all(RdSpace.xxl),
        child: PageLoading(),
      ),
      error: (e, _) => EmptyState(
        icon: RdIcons.error,
        title: 'Could not read the save history',
        message: '$e',
        action: RdButton(
          id: 'saves:retry',
          label: 'Try again',
          icon: RdIcons.refresh,
          onPressed: () => ref.invalidate(saveHistoryProvider(gameId)),
        ),
      ),
      data: (h) => _History(gameId: gameId, history: h),
    );
  }
}

class _History extends StatelessWidget {
  const _History({required this.gameId, required this.history});

  final int gameId;
  final SaveHistory history;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final h = history;
    final folder = switch (h.folder) {
      SaveFolderState_Ok() => null,
      SaveFolderState_NoSaveSupport() => 'RommDeck does not know where this game\'s emulator keeps saves, so they are not synced.',
      SaveFolderState_Unreadable(:final reason) =>
        'RommDeck cannot read this game\'s save folder ($reason). Its saves wait until it can.',
    };
    if (h.slots.isEmpty && h.conflicts.isEmpty) {
      return EmptyState(
        icon: RdIcons.save,
        title: 'No saves yet',
        message:
            folder ??
            'Saves appear here after you play. Every version is kept on this '
                'device and synced with RomM.',
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final conflict in h.conflicts)
          _Notice(
            id: 'saves:conflict:${conflict.id}',
            icon: RdIcons.syncProblem,
            color: c.danger,
            text:
                'The ${slotLabel(conflict.slot).toLowerCase()} changed here and on '
                '${conflict.server.device ?? 'another device'}. Choose which to keep; '
                'the other stays in the history.',
            action: 'Resolve',
            onAction: () => GameActions.of(context).resolve(conflict),
          ),
        if (folder != null)
          _Notice(
            id: 'saves:folder',
            icon: RdIcons.warning,
            color: c.warning,
            text: folder,
          ),
        for (final slot in h.slots)
          _Slot(gameId: gameId, slot: slot, retention: h.retention),
      ],
    );
  }
}

class _Notice extends StatelessWidget {
  const _Notice({
    required this.id,
    required this.icon,
    required this.color,
    required this.text,
    this.action,
    this.onAction,
  });

  final String id;
  final IconData icon;
  final Color color;
  final String text;
  final String? action;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    final body = Container(
      padding: const EdgeInsets.all(RdSpace.lg),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(context.radii.lg),
      ),
      child: Row(
        children: [
          RdIconView(icon, color: color),
          const SizedBox(width: RdSpace.md),
          Expanded(child: Text(text, style: context.text.bodyLarge)),
          if (action != null) ...[
            const SizedBox(width: RdSpace.md),
            RdButton(
              id: '$id:action',
              label: action!,
              kind: RdButtonKind.primary,
              onPressed: onAction,
            ),
          ],
        ],
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: RdSpace.lg),
      child: action == null
          ? NavFocusable(
              id: id,
              label: text,
              focusScale: 1.01,
              radius: context.radii.lg,
              child: body,
            )
          : body,
    );
  }
}

class _Slot extends StatelessWidget {
  const _Slot({
    required this.gameId,
    required this.slot,
    required this.retention,
  });

  final int gameId;
  final SaveSlot slot;
  final int retention;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final statusColor = saveStatusColor(c, slot.status);
    return Container(
      margin: const EdgeInsets.only(bottom: RdSpace.lg),
      padding: const EdgeInsets.all(RdSpace.lg),
      decoration: BoxDecoration(
        color: c.glassFillStrong.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(context.radii.lg),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: RdSpace.sm,
            runSpacing: RdSpace.sm,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              RdIconView(RdIcons.save, size: 22, color: c.text),
              Text(slotLabel(slot.slot), style: context.text.titleLarge),
              if (slot.current)
                InfoChip(
                  'Playing',
                  icon: RdIcons.gamepad,
                  color: c.accentColor,
                ),
              InfoChip(slot.emulator, icon: RdIcons.cpu),
              InfoChip(
                saveStatusLabel(slot.status),
                icon: saveStatusIcon(slot.status),
                color: statusColor,
              ),
            ],
          ),
          const SizedBox(height: RdSpace.xs),
          Text(
            slot.lastSynced == null
                ? 'Not synced with RomM yet'
                : 'Last synced ${formatDateTime(slot.lastSynced)}',
            style: context.text.bodySmall?.copyWith(color: c.textMuted),
          ),
          const SizedBox(height: RdSpace.md),
          for (final v in slot.versions)
            Padding(
              padding: const EdgeInsets.only(bottom: RdSpace.sm),
              child: _Version(
                gameId: gameId,
                slot: slot,
                version: v,
                retention: retention,
              ),
            ),
        ],
      ),
    );
  }
}

class _Version extends StatelessWidget {
  const _Version({
    required this.gameId,
    required this.slot,
    required this.version,
    required this.retention,
  });

  final int gameId;
  final SaveSlot slot;
  final SaveEntry version;
  final int retention;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final v = version;
    void open() => SaveActions.of(context, gameId).menu(slot, v);
    final details = [
      saveDeviceLabel(v),
      saveOriginLabel(v.origin),
      formatBytes(v.size),
      if (v.playMinutes != null && v.playMinutes! > 0)
        '${formatPlaytime(v.playMinutes)} played',
    ].join(' · ');
    final note = saveKeepNote(v.keep, retention);
    return NavFocusable(
      id: 'version:${v.id}',
      group: 'versions',
      label: 'Save from ${formatDateTime(v.createdAt)}',
      confirmLabel: v.isHead ? 'Options' : 'Restore, pin, export',
      onConfirm: open,
      onOptions: open,
      focusScale: 1.02,
      radius: context.radii.md,
      child: Container(
        padding: const EdgeInsets.symmetric(
          horizontal: RdSpace.lg,
          vertical: RdSpace.md,
        ),
        decoration: BoxDecoration(
          color: v.isHead ? c.accentColor.withValues(alpha: 0.12) : c.chip,
          borderRadius: BorderRadius.circular(context.radii.md),
        ),
        child: Row(
          children: [
            RdIconView(
              v.isHead
                  ? RdIcons.radioOn
                  : v.origin == SaveOrigin.restored
                  ? RdIcons.history
                  : RdIcons.save,
              size: 20,
              color: v.isHead ? c.accentColor : c.textMuted,
            ),
            const SizedBox(width: RdSpace.md),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    formatDateTime(v.createdAt),
                    style: context.text.titleSmall,
                  ),
                  Text(
                    details,
                    style: context.text.bodySmall?.copyWith(color: c.textMuted),
                  ),
                  if (note != null)
                    Text(
                      note,
                      style: context.text.bodySmall?.copyWith(
                        color: v.keep == SaveKeep.mayBeRemoved
                            ? c.warning
                            : c.textFaint,
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(width: RdSpace.sm),
            Wrap(
              spacing: 6,
              runSpacing: 6,
              alignment: WrapAlignment.end,
              children: [
                if (v.isHead) InfoChip('Current', color: c.accentColor),
                if (v.pinned) const InfoChip('Pinned', icon: RdIcons.pin),
                if (v.waiting)
                  InfoChip('Waiting', icon: RdIcons.hourglass, color: c.warning)
                else if (v.onServer)
                  const InfoChip('On RomM', icon: RdIcons.synced),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
