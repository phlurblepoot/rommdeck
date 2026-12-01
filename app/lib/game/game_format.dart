/// Words and dates for the game page. Display only: what each state means is
/// decided in the core (`rd_sync::history`, `rd_core::game_page`).
library;

import '../core/bridge.dart';

const _months = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'May',
  'Jun',
  'Jul',
  'Aug',
  'Sep',
  'Oct',
  'Nov',
  'Dec',
];

/// "12 Apr 1993" from `1993-04-12`.
String formatDate(String? isoDate) {
  if (isoDate == null) return 'Unknown';
  final d = DateTime.tryParse(isoDate);
  if (d == null) return isoDate;
  return '${d.day} ${_months[d.month - 1]} ${d.year}';
}

/// "30 Nov" from a week's Monday, `2026-11-30`.
String formatShortDate(String isoDate) {
  final d = DateTime.tryParse(isoDate);
  if (d == null) return isoDate;
  return '${d.day} ${_months[d.month - 1]}';
}

/// A slot's name: the main line is "Main save"; playthroughs keep theirs.
String slotLabel(String slot) => switch (slot) {
  'autosave' => 'Main save',
  'hardcore' => 'Hardcore save',
  _ => slot,
};

String saveOriginLabel(SaveOrigin o) => switch (o) {
  SaveOrigin.playedHere => 'Played here',
  SaveOrigin.downloaded => 'From RomM',
  SaveOrigin.foundOnDisk => 'Found on disk',
  SaveOrigin.restored => 'Restored',
  SaveOrigin.imported => 'Imported',
};

/// Why the vault keeps a version, as a short note (null: nothing to say).
String? saveKeepNote(SaveKeep k, int retention) => switch (k) {
  SaveKeep.current => null,
  SaveKeep.pinned => 'Pinned: always kept',
  SaveKeep.unsynced => 'Kept until it is on RomM',
  SaveKeep.conflict => 'Kept while the conflict is open',
  SaveKeep.recent => null,
  SaveKeep.mayBeRemoved =>
    'Older than the newest $retention: removed at the next sync unless pinned',
};

/// Why a version cannot be restored now (null: it can, or it is current).
String? restoreBlockedReason(SaveRestoreCheck check) => switch (check) {
  SaveRestoreCheck_Available() || SaveRestoreCheck_AlreadyCurrent() => null,
  SaveRestoreCheck_Running() => 'Quit the game first: it is running.',
  SaveRestoreCheck_NoSaveFolder() =>
    'RommDeck does not know where this game\'s emulator keeps saves.',
  SaveRestoreCheck_Unreadable(:final reason) =>
    'RommDeck cannot read the save folder ($reason).',
  SaveRestoreCheck_OtherEmulator(
    :final versionEmulator,
    :final currentEmulator,
  ) =>
    'This save is from $versionEmulator; the game now plays in $currentEmulator, which cannot read it.',
  SaveRestoreCheck_ConflictOpen() =>
    'A save conflict waits on this game. Answer it first.',
};

/// The device a version came from.
String saveDeviceLabel(SaveEntry e) =>
    e.device ?? (e.origin == SaveOrigin.downloaded ? 'RomM' : 'Unknown device');
