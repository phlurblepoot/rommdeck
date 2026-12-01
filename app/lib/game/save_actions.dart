import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/providers.dart';
import '../theme/rd_icons.dart';
import '../theme/tokens.dart';
import '../widgets/buttons.dart';
import '../widgets/dialogs.dart';
import '../widgets/game_actions.dart';
import 'game_format.dart';
import 'game_providers.dart';

/// The save history's actions (design 03 §3.6): restore, pin and export a
/// version. The core decides what each does and whether it can; this asks,
/// calls the core, and says what happened.
class SaveActions {
  SaveActions._(this._container, this._navigator, this.gameId);

  factory SaveActions.of(BuildContext context, int gameId) => SaveActions._(
    ProviderScope.containerOf(context, listen: false),
    Navigator.of(context, rootNavigator: true),
    gameId,
  );

  final ProviderContainer _container;
  final NavigatorState _navigator;
  final int gameId;

  RommBridge get _bridge => _container.read(bridgeProvider);
  BuildContext get _context => _navigator.context;

  void _toast(NoticeLevel level, String message) =>
      _container.read(toastProvider.notifier).show(level, message);

  void _refresh() {
    _container.invalidate(saveHistoryProvider(gameId));
    _container.invalidate(gameDetailProvider(gameId));
    _container.invalidate(pendingConflictsProvider);
  }

  /// The menu of one version: restore, pin or unpin, export.
  Future<void> menu(SaveSlot slot, SaveEntry v) async {
    if (!_navigator.mounted) return;
    final blocked = restoreBlockedReason(v.restore);
    final current = v.restore is SaveRestoreCheck_AlreadyCurrent;
    await showRdDialog<void>(
      _context,
      scopeId: 'dialog/save-version',
      maxWidth: 460,
      builder: (context, close) {
        Widget item(
          String id,
          String label,
          IconData icon,
          VoidCallback? action, {
          bool autofocus = false,
        }) => Padding(
          padding: const EdgeInsets.only(bottom: RdSpace.sm),
          child: RdButton(
            id: id,
            label: label,
            icon: icon,
            group: 'menu',
            expand: true,
            autofocus: autofocus,
            onPressed: action == null
                ? null
                : () {
                    close();
                    action();
                  },
          ),
        );
        final c = context.rd;
        return RdDialogBody(
          title: formatDateTime(v.createdAt),
          icon: RdIcons.save,
          message:
              '${slotLabel(slot.slot)} · ${saveDeviceLabel(v)} · '
              '${saveOriginLabel(v.origin)} · ${formatBytes(v.size)}',
          content: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (blocked != null) ...[
                Text(
                  blocked,
                  style: context.text.bodyMedium?.copyWith(color: c.warning),
                ),
                const SizedBox(height: RdSpace.md),
              ],
              if (!current)
                item(
                  'restore',
                  'Restore this save',
                  RdIcons.history,
                  blocked == null ? () => restore(slot, v) : null,
                  autofocus: blocked == null,
                ),
              item(
                'pin',
                v.pinned ? 'Unpin' : 'Pin: always keep it',
                RdIcons.pin,
                () => pin(v, pinned: !v.pinned),
                autofocus: blocked != null || current,
              ),
              item(
                'export',
                'Export to a file…',
                RdIcons.upload,
                () => export(v),
              ),
            ],
          ),
        );
      },
    );
  }

  /// Ask, then restore. The core writes the version back as a new current
  /// save and syncs it; the save it replaces stays in the history.
  Future<void> restore(SaveSlot slot, SaveEntry v) async {
    final otherSlot = switch (v.restore) {
      SaveRestoreCheck_Available(:final otherSlot) => otherSlot,
      _ => false,
    };
    final context = _context;
    final ok = await confirmDialog(
      context,
      scopeId: 'dialog/restore-save',
      title: 'Restore the save from ${formatDateTime(v.createdAt)}?',
      message: [
        if (otherSlot)
          'It is copied into your main save and becomes the one you play.'
        else
          'It becomes the save you play.',
        'RommDeck uploads it to RomM as a new version, so your other devices get it too.',
        'The save it replaces stays in this list: nothing is deleted.',
      ].join(' '),
      confirmLabel: 'Restore',
      icon: RdIcons.history,
    );
    if (!ok || !context.mounted) return;
    // Captured now: the conflict prompt may be needed after the await.
    final prompt = GameActions.of(context);
    try {
      final result = await _bridge.restoreSave(v.id);
      _refresh();
      switch (result) {
        case RestoreSaveResult_Synced():
          _toast(NoticeLevel.success, 'Save restored and uploaded to RomM');
        case RestoreSaveResult_Waiting():
          _toast(
            NoticeLevel.info,
            'Save restored. It uploads to RomM when RommDeck can reach it.',
          );
        case RestoreSaveResult_AlreadyCurrent():
          _toast(NoticeLevel.info, 'That is already the current save');
        case RestoreSaveResult_NotRestored(:final why):
          _toast(
            NoticeLevel.warning,
            restoreBlockedReason(why) ?? 'The save was not restored',
          );
        case RestoreSaveResult_Conflict(:final conflict):
          // Restored here, but another device moved on meanwhile: ask now
          // (answering never starts the game).
          _toast(
            NoticeLevel.warning,
            'Save restored here, but ${conflict.server.device ?? 'another device'} changed it too',
          );
          await prompt.resolve(conflict);
          _refresh();
      }
    } catch (e) {
      _toast(NoticeLevel.error, 'Could not restore the save: $e');
    }
  }

  Future<void> pin(SaveEntry v, {required bool pinned}) async {
    try {
      final r = await _bridge.pinSave(v.id, pinned: pinned);
      _refresh();
      if (r.serverPinned == false) {
        _toast(
          NoticeLevel.warning,
          pinned
              ? 'Pinned here. RomM could not pin it right now; pin it again later.'
              : 'Unpinned here. RomM could not unpin it right now.',
        );
      } else {
        _toast(
          NoticeLevel.success,
          pinned ? 'Pinned: this save is always kept' : 'Unpinned',
        );
      }
    } catch (e) {
      _toast(NoticeLevel.error, 'Could not change the pin: $e');
    }
  }

  /// Desktop asks for a folder; Android, which has no picker, saves to
  /// Download (with all-files access) or the app's own shared folder, as
  /// for diagnostics.
  Future<void> export(SaveEntry v) async {
    final platform = _container.read(platformServicesProvider);
    final context = _context;
    try {
      final String? folder;
      if (platform.hasFolderPicker) {
        folder = await platform.pickFolder(confirmButtonText: 'Export here');
        if (folder == null) return; // Cancelled.
      } else {
        folder = await _bridge.androidExportFolder(
          allFilesAccess: await platform.hasAllFilesAccess() ?? false,
          appFilesDir: await platform.appFilesFolder(),
        );
      }
      if (folder == null) {
        _toast(
          NoticeLevel.error,
          'Could not export the save: shared storage is not available',
        );
        return;
      }
      final path = await _bridge.exportSave(v.id, folder);
      if (!context.mounted) {
        _toast(NoticeLevel.success, 'Save exported to $path');
        return;
      }
      await infoDialog(
        context,
        scopeId: 'dialog/save-exported',
        title: 'Save exported',
        icon: RdIcons.upload,
        message:
            'A copy of this save is in the file below. RommDeck keeps its own '
            'copy in the save history.\n\n$path',
      );
    } catch (e) {
      _toast(NoticeLevel.error, 'Could not export the save: $e');
    }
  }
}
