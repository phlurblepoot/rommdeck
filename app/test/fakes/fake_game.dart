import 'package:rommdeck/core/bridge.dart';

/// The game page half of the fake core (`api::game`): facts, a save
/// history in memory that restore and pin change the way the core does
/// (a restore adds a new current version and never removes one), and a
/// fixed activity with twelve weeks.
mixin FakeGame {
  /// Game page calls, in order.
  final List<String> gameCalls = [];

  /// What the next restore answers instead of restoring (e.g. a conflict).
  RestoreSaveResult? nextRestore;

  /// Where exports were written.
  final List<String> exports = [];

  /// Open conflicts the Saves tab lists.
  List<ConflictInfo> saveConflicts = const [];

  /// The history of game 106 ("Sky Garden"): three versions of the slot
  /// being played and one of another playthrough.
  final Map<int, List<(String slot, SaveEntry entry)>> saves = {
    106: [
      ('autosave', entry(3, '2026-11-29T21:03:00Z', isHead: true)),
      (
        'autosave',
        entry(
          2,
          '2026-11-27T18:40:00Z',
          origin: SaveOrigin.downloaded,
          device: null,
        ),
      ),
      ('autosave', entry(1, '2026-11-24T20:15:00Z', pinned: true)),
      (
        'From Desktop PC, 2026-11-26 19:12',
        entry(4, '2026-11-26T19:12:00Z', device: 'Desktop PC', otherSlot: true),
      ),
    ],
  };

  static SaveEntry entry(
    int id,
    String at, {
    bool isHead = false,
    bool pinned = false,
    SaveOrigin origin = SaveOrigin.playedHere,
    String? device = 'Demo device',
    bool otherSlot = false,
  }) => SaveEntry(
    id: id,
    createdAt: at,
    device: device,
    thisDevice: device == 'Demo device',
    origin: origin,
    size: BigInt.from(8192),
    isHead: isHead,
    pinned: pinned,
    onServer: true,
    waiting: false,
    playMinutes: origin == SaveOrigin.playedHere ? 42 : null,
    keep: isHead
        ? SaveKeep.current
        : pinned
        ? SaveKeep.pinned
        : SaveKeep.recent,
    restore: isHead
        ? const SaveRestoreCheck.alreadyCurrent()
        : SaveRestoreCheck.available(otherSlot: otherSlot),
  );

  Future<GameFacts> gameFacts(int gameId) async {
    gameCalls.add('gameFacts $gameId');
    return GameFacts(
      developers: const ['Demo Studio'],
      publishers: const ['RommDeck Sample Publishing'],
      companies: const ['Demo Studio'],
      genres: const ['Puzzle'],
      franchises: const [],
      releaseDate: '1993-04-12',
      regions: const ['USA'],
      languages: const ['English'],
      playerCount: '1',
      rating: 81,
      fileName: 'Sky Garden (USA).sfc',
      sizeBytes: BigInt.from(1 << 20),
      fileCount: 1,
      youtubeVideoId: gameId == 106 ? 'abcdefghijk' : null,
      playtimeHereMinutes: 135,
      playtimeTotalMinutes: 230,
      siblings: const [],
    );
  }

  Future<SaveHistory> saveHistory(int gameId) async {
    gameCalls.add('saveHistory $gameId');
    final list = saves[gameId] ?? const [];
    final slots = <SaveSlot>[];
    for (final (slot, e) in list) {
      final i = slots.indexWhere((s) => s.slot == slot);
      if (i < 0) {
        slots.add(
          SaveSlot(
            slot: slot,
            emulator: 'snes9x',
            ext: 'srm',
            current: slot == 'autosave',
            status: SyncBadge.synced,
            lastSynced: '2026-11-29T21:04:00Z',
            versions: [e],
          ),
        );
      } else {
        slots[i] = SaveSlot(
          slot: slots[i].slot,
          emulator: slots[i].emulator,
          ext: slots[i].ext,
          current: slots[i].current,
          status: slots[i].status,
          lastSynced: slots[i].lastSynced,
          versions: [...slots[i].versions, e],
        );
      }
    }
    return SaveHistory(
      slots: slots,
      conflicts: saveConflicts,
      retention: 10,
      folder: const SaveFolderState.ok(),
    );
  }

  Future<RestoreSaveResult> restoreSave(int versionId) async {
    gameCalls.add('restoreSave $versionId');
    final scripted = nextRestore;
    if (scripted != null) {
      nextRestore = null;
      return scripted;
    }
    for (final MapEntry(key: game, value: list) in saves.entries) {
      final found = list.where((x) => x.$2.id == versionId).firstOrNull;
      if (found == null) continue;
      if (found.$2.isHead && found.$1 == 'autosave') {
        return const RestoreSaveResult.alreadyCurrent();
      }
      final nextId =
          list.map((x) => x.$2.id).reduce((a, b) => a > b ? a : b) + 1;
      saves[game] = [
        (
          'autosave',
          entry(
            nextId,
            '2026-12-01T10:00:00Z',
            isHead: true,
            origin: SaveOrigin.restored,
          ),
        ),
        for (final (slot, e) in list)
          (
            slot,
            slot == 'autosave' && e.isHead
                ? entry(
                    e.id,
                    e.createdAt,
                    pinned: e.pinned,
                    origin: e.origin,
                    device: e.device,
                  )
                : e,
          ),
      ];
      return const RestoreSaveResult.synced();
    }
    throw StateError('no save version $versionId');
  }

  Future<PinSaveResult> pinSave(int versionId, {required bool pinned}) async {
    gameCalls.add('pinSave $versionId $pinned');
    for (final MapEntry(key: game, value: list) in saves.entries) {
      final i = list.indexWhere((x) => x.$2.id == versionId);
      if (i < 0) continue;
      final (slot, e) = list[i];
      final changed = e.pinned != pinned;
      saves[game] = [...list]
        ..[i] = (
          slot,
          entry(
            e.id,
            e.createdAt,
            isHead: e.isHead,
            pinned: pinned,
            origin: e.origin,
            device: e.device,
            otherSlot: slot != 'autosave',
          ),
        );
      return PinSaveResult(changed: changed);
    }
    throw StateError('no save version $versionId');
  }

  Future<String> exportSave(int versionId, String destDir) async {
    gameCalls.add('exportSave $versionId $destDir');
    final path = '$destDir/Sky Garden - autosave - 2026-11-29 21.03.00 UTC.srm';
    exports.add(path);
    return path;
  }

  /// Minutes per week, oldest first (12 weeks).
  List<int> weekMinutes = const [0, 30, 45, 0, 90, 120, 15, 0, 60, 75, 40, 25];

  Future<GameActivity> gameActivity(
    int gameId, {
    required int utcOffsetMinutes,
    int weeks = 12,
  }) async {
    gameCalls.add('gameActivity $gameId $weeks');
    final start = DateTime.utc(2026, 9, 14);
    return GameActivity(
      sessions: const [
        PlaySessionInfo(
          id: 2,
          startedAt: '2026-11-29T20:00:00Z',
          endedAt: '2026-11-29T20:25:00Z',
          minutes: 25,
          player: 'RetroArch · snes9x',
          uploaded: true,
        ),
        PlaySessionInfo(
          id: 1,
          startedAt: '2026-11-24T19:00:00Z',
          endedAt: '2026-11-24T20:15:00Z',
          minutes: 75,
          player: 'RetroArch · snes9x',
          uploaded: true,
        ),
      ],
      sessionCount: 2,
      minutesHere: 135,
      minutesAllDevices: 230,
      weeks: [
        for (var i = 0; i < weekMinutes.length; i++)
          WeekPlaytime(
            weekStart: start
                .add(Duration(days: 7 * i))
                .toIso8601String()
                .substring(0, 10),
            minutes: weekMinutes[i],
          ),
      ],
      firstPlayed: '2026-09-20T19:00:00Z',
      lastPlayed: '2026-11-29T20:00:00Z',
      longestMinutes: 75,
    );
  }
}
