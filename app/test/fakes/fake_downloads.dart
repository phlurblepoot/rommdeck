import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show Int64List;
import 'package:rommdeck/core/bridge.dart';

/// The downloads half of the fake core (`api::app` downloads and
/// `api::downloads`): a queue in memory with the core's order (running,
/// then waiting in their order, then failed), installed games in two
/// folders, and "Free up space" in the core's order (untouched longest
/// first, then the bigger game). Empty queue unless a test seeds one.
mixin FakeDownloads {
  List<GameTile> get games;

  /// Downloads calls, in order.
  final List<String> downloadCalls = [];

  List<DownloadItem> queue = [];

  /// Each installed game's folder, size and install date.
  final Map<int, ({int root, int size, String? installedAt})> installs = {
    100: (root: 1, size: 512 << 10, installedAt: '2026-03-01T10:00:00Z'),
    105: (root: 1, size: 3 << 20, installedAt: '2026-05-01T10:00:00Z'),
    106: (root: 2, size: 450 << 20, installedAt: '2026-01-10T10:00:00Z'),
  };

  final List<(int id, String path, String? label, int free)> storageRoots = [
    (1, '/storage/emulated/0/RommDeck/Library', 'Internal storage', 30 << 30),
    (2, '/storage/1234-ABCD/RommDeck', 'SD card', 41 << 30),
  ];

  static GameTile queuedTile(int id, String name, InstallStatus install) =>
      GameTile(
        id: id,
        platformId: 8,
        platformSlug: 'psx',
        platformName: 'PlayStation',
        name: name,
        color: 0xFF868E96,
        install: install,
        sync_: SyncBadge.none,
        favorite: false,
      );

  static DownloadItem item(
    int id,
    String name,
    String state, {
    int received = 0,
    int total = 400 << 20,
    int? bytesPerSec,
    int? etaSecs,
    String? error,
  }) => DownloadItem(
    game: queuedTile(id, name, switch (state) {
      'paused' => InstallStatus.paused(progress: received / total),
      'queued' => const InstallStatus.queued(),
      'failed' => InstallStatus.failed(
        failure: DownloadFailure.other(detail: error ?? 'failed'),
      ),
      _ => InstallStatus.downloading(progress: received / total),
    }),
    received: BigInt.from(received),
    total: BigInt.from(total),
    state: DownloadState.values.byName(state),
    error: error == null ? null : DownloadFailure.other(detail: error),
    bytesPerSec: bytesPerSec == null ? null : BigInt.from(bytesPerSec),
    etaSecs: etaSecs == null ? null : BigInt.from(etaSecs),
  );

  /// A queue like the demo's: one running, three waiting (one paused), one
  /// failed.
  void seedQueue() {
    queue = [
      item(
        201,
        'Midnight Metro',
        'downloading',
        received: 120 << 20,
        bytesPerSec: 3 << 20,
        etaSecs: 94,
      ),
      item(202, 'Folded Worlds', 'queued'),
      item(203, 'Twin Discs', 'paused', received: 200 << 20),
      item(204, 'Summit Rally 64', 'queued'),
      item(
        205,
        'Polygon Pilots',
        'failed',
        error: 'The server stopped answering.',
      ),
    ];
  }

  static bool _waiting(DownloadItem d) =>
      d.state == DownloadState.queued || d.state == DownloadState.paused;

  List<int> get waitingOrder => [
    for (final d in queue)
      if (_waiting(d)) d.game.id,
  ];

  Future<List<DownloadItem>> downloads() async => List.of(queue);

  void _setState(int id, String state) {
    queue = [
      for (final d in queue)
        d.game.id == id
            ? item(
                d.game.id,
                d.game.name,
                state,
                received: d.received.toInt(),
                total: d.total.toInt(),
              )
            : d,
    ];
  }

  Future<void> downloadPause(int gameId) async {
    downloadCalls.add('pause $gameId');
    _setState(gameId, 'paused');
  }

  Future<void> downloadResume(int gameId) async {
    downloadCalls.add('resume $gameId');
    _setState(gameId, 'queued');
  }

  Future<void> downloadCancel(int gameId) async {
    downloadCalls.add('cancel $gameId');
    queue = queue.where((d) => d.game.id != gameId).toList();
  }

  Future<void> uninstallGame(int gameId) async {
    downloadCalls.add('uninstall $gameId');
    installs.remove(gameId);
  }

  Future<List<DownloadItem>> downloadMove(int gameId, int position) async {
    downloadCalls.add('move $gameId $position');
    final waiting = queue.where(_waiting).toList();
    final from = waiting.indexWhere((d) => d.game.id == gameId);
    if (from < 0) throw StateError('only a waiting download can be moved');
    final moved = waiting.removeAt(from);
    waiting.insert(position.clamp(0, waiting.length), moved);
    queue = [
      ...queue.where((d) => !_waiting(d) && d.state != DownloadState.failed),
      ...waiting,
      ...queue.where((d) => d.state == DownloadState.failed),
    ];
    return List.of(queue);
  }

  List<InstalledGame> _installed() => [
    for (final g in games)
      if (installs[g.id] case final i?
          when g.install is InstallStatus_Installed)
        InstalledGame(
          game: g,
          rootId: i.root,
          sizeBytes: BigInt.from(i.size),
          installedAt: i.installedAt,
          lastPlayed: g.lastPlayed,
        ),
  ];

  Future<StorageOverview> storageOverview() async {
    final installed = _installed();
    return StorageOverview(
      roots: [
        for (final (id, path, label, free) in storageRoots)
          () {
            final mine = installed.where((g) => g.rootId == id).toList()
              ..sort((a, b) => b.sizeBytes.compareTo(a.sizeBytes));
            final used = mine.fold(BigInt.zero, (s, g) => s + g.sizeBytes);
            return StorageRoot(
              root: LibraryRootInfo(
                id: id,
                path: path,
                freeBytes: BigInt.from(free),
                usedByGames: used,
              ),
              volume: label == 'SD card'
                  ? StorageVolume.sdCard
                  : label == null
                  ? null
                  : StorageVolume.internal,
              games: mine,
            );
          }(),
      ],
      elsewhere: const [],
    );
  }

  static String _touched(InstalledGame g) {
    final played = g.lastPlayed ?? '';
    final installed = g.installedAt ?? '';
    return played.compareTo(installed) > 0 ? played : installed;
  }

  Future<List<InstalledGame>> freeUpCandidates() async {
    final list = _installed()
      ..sort((a, b) {
        final t = _touched(a).compareTo(_touched(b));
        return t != 0 ? t : b.sizeBytes.compareTo(a.sizeBytes);
      });
    return list;
  }

  Future<UninstallReport> uninstallGames(List<int> gameIds) async {
    downloadCalls.add('uninstallGames ${gameIds.join(',')}');
    var freed = 0;
    final removed = <int>[];
    for (final id in gameIds) {
      final i = installs.remove(id);
      if (i == null) continue;
      freed += i.size;
      removed.add(id);
    }
    return UninstallReport(
      removed: Int64List.fromList(removed),
      freedBytes: BigInt.from(freed),
      failed: const [],
    );
  }
}
