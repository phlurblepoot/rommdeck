/// Words and dates for the game page. Display only: what each state means is
/// decided in the core (`rd_sync::history`, `rd_core::game_page`).
library;

import 'package:intl/intl.dart' show DateFormat;

import '../core/bridge.dart';
import '../core/format.dart' as fmt;
import '../l10n/l10n.dart';

/// "12 Apr 1993" from `1993-04-12`.
String formatIsoDate(AppLocalizations l, String? isoDate) {
  if (isoDate == null) return l.formatUnknown;
  final d = DateTime.tryParse(isoDate);
  if (d == null) return isoDate;
  return fmt.formatDate(l, d);
}

/// "30 Nov" from a week's Monday, `2026-11-30`.
String formatShortDate(AppLocalizations l, String isoDate) {
  final d = DateTime.tryParse(isoDate);
  if (d == null) return isoDate;
  return DateFormat(l.formatDayMonthPattern, l.localeName).format(d);
}

/// A slot's name: the main line is "Main save"; playthroughs keep theirs.
String slotLabel(AppLocalizations l, String slot) => switch (slot) {
  'autosave' => l.saveSlotMain,
  'hardcore' => l.saveSlotHardcore,
  _ => slot,
};

String saveOriginLabel(AppLocalizations l, SaveOrigin o) => switch (o) {
  SaveOrigin.playedHere => l.saveOriginPlayedHere,
  SaveOrigin.downloaded => l.saveOriginDownloaded,
  SaveOrigin.foundOnDisk => l.saveOriginFoundOnDisk,
  SaveOrigin.restored => l.saveOriginRestored,
  SaveOrigin.imported => l.saveOriginImported,
};

/// Why the vault keeps a version, as a short note (null: nothing to say).
String? saveKeepNote(AppLocalizations l, SaveKeep k, int retention) =>
    switch (k) {
      SaveKeep.current => null,
      SaveKeep.pinned => l.saveKeepPinned,
      SaveKeep.unsynced => l.saveKeepUnsynced,
      SaveKeep.conflict => l.saveKeepConflict,
      SaveKeep.recent => null,
      SaveKeep.mayBeRemoved => l.saveKeepMayBeRemoved(retention),
    };

/// Why a version cannot be restored now (null: it can, or it is current).
/// The core decides (`SaveRestoreCheck`); this words it.
String? restoreBlockedReason(AppLocalizations l, SaveRestoreCheck check) =>
    switch (check) {
      SaveRestoreCheck_Available() || SaveRestoreCheck_AlreadyCurrent() => null,
      SaveRestoreCheck_Running() => l.restoreBlockedRunning,
      SaveRestoreCheck_NoSaveFolder() => l.restoreBlockedNoSaveFolder,
      SaveRestoreCheck_Unreadable(:final reason) => l.restoreBlockedUnreadable(
        reason,
      ),
      SaveRestoreCheck_OtherEmulator(
        :final versionEmulator,
        :final currentEmulator,
      ) =>
        l.restoreBlockedOtherEmulator(versionEmulator, currentEmulator),
      SaveRestoreCheck_ConflictOpen() => l.restoreBlockedConflictOpen,
    };

/// The device a version came from.
String saveDeviceLabel(AppLocalizations l, SaveEntry e) =>
    e.device ??
    (e.origin == SaveOrigin.downloaded
        ? l.saveDeviceRomm
        : l.saveDeviceUnknown);
