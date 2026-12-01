import 'dart:async';

import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/core/platform_services.dart';

/// An in-memory stand-in for the Rust core, shaped like the demo backend:
/// pairing approves on the third poll and "Harbor Lights" has a save conflict.
class FakeBridge implements RommBridge {
  FakeBridge({this.paired = true, this.approveOnPoll = 3, this.pollScript});

  bool paired;
  final int approveOnPoll;

  /// When set, pairPoll answers from this list in order (repeating the last).
  final List<PairState>? pollScript;
  int polls = 0;
  final List<String> calls = [];
  final StreamController<AppEvent> eventsController =
      StreamController<AppEvent>.broadcast();

  /// The last conflict choice sent to the core.
  ConflictChoiceDto? lastChoice;

  static GameTile tile(
    int id,
    String name, {
    int platformId = 2,
    String slug = 'snes',
    String platformName = 'Super Nintendo',
    InstallStatus install = const InstallStatus.installed(),
    SyncBadge sync = SyncBadge.synced,
    bool favorite = false,
    String? lastPlayed,
  }) => GameTile(
    id: id,
    platformId: platformId,
    platformSlug: slug,
    platformName: platformName,
    name: name,
    color: 0xFF7A5CFF,
    install: install,
    sync_: sync,
    favorite: favorite,
    lastPlayed: lastPlayed,
  );

  final List<GameTile> games = [
    tile(
      100,
      'Lantern Keep',
      platformId: 1,
      slug: 'nes',
      platformName: 'NES',
      lastPlayed: '2026-11-29T10:15:00Z',
    ),
    tile(
      101,
      'Pixel Racer',
      platformId: 1,
      slug: 'nes',
      platformName: 'NES',
      install: const InstallStatus.notInstalled(),
    ),
    tile(
      105,
      'Harbor Lights',
      sync: SyncBadge.conflict,
      lastPlayed: '2026-11-28T10:15:00Z',
    ),
    tile(106, 'Sky Garden', lastPlayed: '2026-11-27T10:15:00Z'),
    tile(
      107,
      'Crystal Courier',
      install: const InstallStatus.notInstalled(),
      favorite: true,
    ),
  ];

  GameTile _game(int id) => games.firstWhere((g) => g.id == id);

  static ConflictInfo conflict({String context = 'pre_launch'}) => ConflictInfo(
    id: 1,
    gameId: 105,
    gameName: 'Harbor Lights',
    slot: 'autosave',
    local: const ConflictSide(
      device: 'This device',
      time: '2026-11-29T20:10:00Z',
      playtimeMinutes: 42,
    ),
    server: const ConflictSide(
      device: 'Desktop PC',
      time: '2026-11-29T22:45:00Z',
      playtimeMinutes: 65,
    ),
    context: context,
  );

  AppStatus get statusNow => AppStatus(
    paired: paired,
    serverUrl: paired ? 'https://romm.example' : null,
    username: paired ? 'player1' : null,
    serverVersion: '5.4.1',
    online: true,
    libraryReady: true,
    demoMode: true,
  );

  void emit(AppEvent event) => eventsController.add(event);

  @override
  Future<AppStatus> start(StartConfig config) async => statusNow;

  @override
  Future<AppStatus> status() async => statusNow;

  @override
  Stream<AppEvent> events() => eventsController.stream;

  @override
  Future<ServerCheck> pairCheckServer(String url) async {
    calls.add('pairCheckServer $url');
    return ServerCheck(
      url: url,
      version: '5.4.1',
      supported: true,
      saveSyncV2: false,
    );
  }

  @override
  Future<PairingCode> pairStart(String url) async {
    calls.add('pairStart $url');
    polls = 0;
    return PairingCode(
      userCode: 'RDCK-2026',
      verificationUrl: '$url/pair/device?user_code=RDCK2026',
      expiresInSecs: 600,
      intervalSecs: 2,
    );
  }

  @override
  Future<PairState> pairPoll() async {
    polls++;
    calls.add('pairPoll');
    final script = pollScript;
    if (script != null) {
      final state = script[(polls - 1).clamp(0, script.length - 1)];
      if (state is PairState_Approved) paired = true;
      return state;
    }
    if (polls >= approveOnPoll) {
      paired = true;
      return const PairState.approved(username: 'player1');
    }
    return const PairState.pending();
  }

  @override
  Future<AppStatus> pairWithToken(String url, String token) async {
    paired = true;
    return statusNow;
  }

  @override
  Future<void> signOut() async => paired = false;

  @override
  Future<void> libraryRefresh() async {}

  @override
  Future<HomeModel> home() async {
    final played = games.where((g) => g.lastPlayed != null).toList()
      ..sort((a, b) => b.lastPlayed!.compareTo(a.lastPlayed!));
    return HomeModel(
      continuePlaying: played.first,
      recentlyPlayed: played.skip(1).toList(),
      recentlyAdded: games,
      platforms: await platforms(),
    );
  }

  @override
  Future<List<PlatformTile>> platforms() async => const [
    PlatformTile(
      id: 1,
      slug: 'nes',
      name: 'NES',
      gameCount: 2,
      installedCount: 1,
      color: 0xFFE5484D,
    ),
    PlatformTile(
      id: 2,
      slug: 'snes',
      name: 'Super Nintendo',
      gameCount: 3,
      installedCount: 2,
      color: 0xFF7A5CFF,
    ),
  ];

  @override
  Future<LibraryPage> libraryPage(
    LibraryQuery query,
    int offset,
    int limit,
  ) async {
    calls.add('libraryPage $offset');
    final items = games
        .where(
          (g) => query.platformId == null || g.platformId == query.platformId,
        )
        .where((g) => !query.favoritesOnly || g.favorite)
        .where(
          (g) =>
              query.search == null ||
              g.name.toLowerCase().contains(query.search!.toLowerCase()),
        )
        .toList();
    return LibraryPage(
      total: items.length,
      offset: offset,
      items: items.skip(offset).take(limit).toList(),
    );
  }

  @override
  Future<GameDetail> gameDetail(int gameId) async => GameDetail(
    tile: _game(gameId),
    summary: 'A sample game.',
    releaseYear: 1993,
    genres: const ['Adventure'],
    companies: const ['Demo Studio'],
    regions: const ['USA'],
    sizeBytes: BigInt.from(1 << 20),
    fileCount: 1,
    screenshotPaths: const [],
    playtimeMinutes: 0,
    saves: const [],
  );

  @override
  Future<void> setFavorite(int gameId, bool favorite) async {}

  @override
  Future<void> downloadGame(int gameId, {required bool playWhenReady}) async =>
      calls.add('downloadGame $gameId $playWhenReady');

  @override
  Future<List<DownloadItem>> downloads() async => const [];

  @override
  Future<void> downloadPause(int gameId) async {}

  @override
  Future<void> downloadResume(int gameId) async {}

  @override
  Future<void> downloadCancel(int gameId) async {}

  @override
  Future<void> uninstallGame(int gameId) async {}

  @override
  Future<PlayOutcome> playGame(int gameId, {bool skipSync = false}) async {
    calls.add('playGame $gameId');
    final game = _game(gameId);
    if (game.install is! InstallStatus_Installed) {
      return const PlayOutcome.needsDownload();
    }
    if (game.name == 'Harbor Lights' && !skipSync) {
      return PlayOutcome.conflict(conflict: conflict());
    }
    return const PlayOutcome.launched();
  }

  @override
  Future<PlayOutcome> resolveConflict(
    int conflictId,
    ConflictChoiceDto choice,
  ) async {
    lastChoice = choice;
    calls.add('resolveConflict $conflictId ${choice.name}');
    return const PlayOutcome.launched();
  }

  @override
  Future<List<ConflictInfo>> pendingConflicts() async => const [];

  @override
  Future<SettingsModel> settings() async =>
      const SettingsModel(libraryRoots: [], emulators: [], statesMode: 'all');

  @override
  Future<void> addLibraryRoot(String path) async {}

  @override
  Future<List<EmulatorInfo>> rescanEmulators() async => const [];

  @override
  Future<void> setEmulatorLocation(String emulatorId, String location) async {
    calls.add('setEmulatorLocation $emulatorId $location');
  }

  /// When set, exportDiagnostics fails with it.
  Object? exportError;

  @override
  Future<String> exportDiagnostics(String destDir) async {
    calls.add('exportDiagnostics $destDir');
    final error = exportError;
    if (error != null) throw error;
    return '$destDir/RommDeck-diagnostics-20261130T101500Z.zip';
  }

  /// Like the core: Download with all-files access, else the app's folder.
  @override
  Future<String?> androidExportFolder({
    required bool allFilesAccess,
    String? appFilesDir,
  }) async => allFilesAccess ? '/storage/emulated/0/Download' : appFilesDir;
}

/// Desktop-like platform services by default: no all-files permission to
/// ask for, and a folder picker that answers [pickedFolder].
class FakePlatformServices implements PlatformServices {
  FakePlatformServices({
    this.access,
    this.folderPicker = true,
    this.pickedFolder,
    this.appFiles,
  });

  bool? access;
  int requests = 0;

  final bool folderPicker;

  /// What the folder picker answers; null is a cancelled dialog.
  String? pickedFolder;
  int picks = 0;

  /// Android's app folder in shared storage.
  String? appFiles;

  @override
  bool get hasFolderPicker => folderPicker;

  @override
  Future<String?> pickFolder({required String confirmButtonText}) async {
    picks++;
    return pickedFolder;
  }

  @override
  Future<String?> appFilesFolder() async => appFiles;

  @override
  Future<bool?> hasAllFilesAccess() async => access;

  @override
  Future<void> requestAllFilesAccess() async {
    requests++;
    access = true;
  }
}
