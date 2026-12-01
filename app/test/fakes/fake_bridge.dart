import 'dart:async';

import 'package:rommdeck/core/bridge.dart';
import 'package:rommdeck/core/platform_services.dart';

import 'fake_appearance.dart';
import 'fake_downloads.dart';
import 'fake_game.dart';
import 'fake_setup.dart';
import 'fake_shell.dart';

/// An in-memory stand-in for the Rust core, shaped like the demo backend:
/// pairing approves on the third poll and "Harbor Lights" has a save conflict.
class FakeBridge
    with FakeAppearance, FakeShell, FakeGame, FakeSetup, FakeDownloads
    implements RommBridge {
  /// An unpaired fake is a fresh install: the wizard has not finished.
  FakeBridge({this.paired = true, this.approveOnPoll = 3, this.pollScript}) {
    onboardingDone = paired;
  }

  @override
  bool paired;
  final int approveOnPoll;

  /// When set, pairPoll answers from this list in order (repeating the last).
  final List<PairState>? pollScript;
  int polls = 0;
  @override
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

  @override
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
    sync_: syncStateNow,
    syncWaiting: syncWaiting.length,
    syncConflicts: syncConflicts.length,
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

  /// A synthetic library of this many games replaces [games] in
  /// [libraryPage] (the performance tests): their names run from A to Z.
  int? syntheticTotal;

  /// Genres by game id, for genre rows and filters.
  final Map<int, List<String>> genres = {
    100: ['Adventure'],
    101: ['Racing'],
    105: ['Adventure', 'Puzzle'],
    106: ['Puzzle'],
    107: ['RPG'],
  };

  /// The collections: regular "Couch co-op" (1) with Pixel Racer and Sky
  /// Garden, and smart "Unfinished" (-1) with the played games.
  bool _inCollection(int id, GameTile g) => switch (id) {
    1 => g.id == 101 || g.id == 106,
    -1 => g.lastPlayed != null,
    _ => false,
  };

  static GameTile synthetic(int i, int total) {
    const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
    final letter = letters[(i * letters.length) ~/ total];
    return tile(
      1000000 + i,
      '$letter game ${i.toString().padLeft(5, '0')}',
      install: const InstallStatus.notInstalled(),
      sync: SyncBadge.none,
    );
  }

  /// The games [query] lists, in its order.
  @override
  List<GameTile> select(LibraryQuery query) {
    final items = games
        .where(
          (g) => query.platformId == null || g.platformId == query.platformId,
        )
        .where((g) => !query.favoritesOnly || g.favorite)
        .where(
          (g) => !query.installedOnly || g.install is InstallStatus_Installed,
        )
        .where(
          (g) => query.played == null || (g.lastPlayed != null) == query.played,
        )
        .where(
          (g) =>
              query.collectionId == null ||
              _inCollection(query.collectionId!, g),
        )
        .where(
          (g) =>
              query.genre == null ||
              (genres[g.id] ?? const []).contains(query.genre),
        )
        .where(
          (g) =>
              query.search == null ||
              g.name.toLowerCase().contains(query.search!.toLowerCase()),
        )
        .toList();
    int order(GameTile a, GameTile b) => switch (query.sort) {
      LibrarySort.lastPlayed => (b.lastPlayed ?? '').compareTo(
        a.lastPlayed ?? '',
      ),
      LibrarySort.recentlyAdded => b.id.compareTo(a.id),
      _ => a.name.compareTo(b.name),
    };
    items.sort(query.reverse ? (a, b) => order(b, a) : order);
    return items;
  }

  @override
  Future<LibraryPage> libraryPage(
    LibraryQuery query,
    int offset,
    int limit,
  ) async {
    calls.add('libraryPage $offset');
    final synthetic = syntheticTotal;
    if (synthetic != null) {
      final end = (offset + limit).clamp(0, synthetic);
      return LibraryPage(
        total: synthetic,
        offset: offset,
        items: [
          for (var i = offset; i < end; i++)
            FakeBridge.synthetic(
              query.reverse ? synthetic - 1 - i : i,
              synthetic,
            ),
        ],
      );
    }
    final items = select(query);
    return LibraryPage(
      total: items.length,
      offset: offset,
      items: items.skip(offset).take(limit).toList(),
    );
  }

  @override
  Future<LibraryFolders> libraryFolders() async {
    calls.add('libraryFolders');
    LibraryFolder folder(
      LibraryFolderKind kind,
      LibraryQuery query, {
      String? name,
      int? color,
    }) => LibraryFolder(
      kind: kind,
      name: name,
      color: color,
      count: select(query).length,
      coverPaths: const [],
      query: query,
    );
    return LibraryFolders(
      smart: [
        folder(const LibraryFolderKind.allGames(), _query()),
        folder(
          const LibraryFolderKind.smart(
            folder: HomeSmartFolder.continuePlaying,
          ),
          _query(played: true, sort: LibrarySort.lastPlayed),
        ),
        folder(
          const LibraryFolderKind.smart(folder: HomeSmartFolder.favorites),
          _query(favoritesOnly: true),
        ),
      ],
      collections: [
        folder(
          const LibraryFolderKind.collection(collectionId: 1, smart: false),
          _query(collectionId: 1),
          name: 'Couch co-op',
          color: 0xFF2FB344,
        ),
        folder(
          const LibraryFolderKind.collection(collectionId: 1, smart: true),
          _query(collectionId: -1),
          name: 'Unfinished',
          color: 0xFF1C7ED6,
        ),
      ],
    );
  }

  /// Letters for name sorts, one run otherwise (the core's real keys are
  /// tested there).
  @override
  Future<LibraryJumpIndex> libraryJumpIndex(LibraryQuery query) async {
    calls.add('libraryJumpIndex');
    final synthetic = syntheticTotal;
    final names = synthetic != null
        ? [
            for (var i = 0; i < synthetic; i++)
              FakeBridge.synthetic(
                query.reverse ? synthetic - 1 - i : i,
                synthetic,
              ).name,
          ]
        : [for (final g in select(query)) g.name];
    final byName = query.sort == LibrarySort.name;
    final jumps = <LibraryJump>[];
    for (final (i, name) in names.indexed) {
      final key = byName ? name.substring(0, 1).toUpperCase() : '';
      final last = jumps.lastOrNull;
      if (last != null && last.key == key) {
        jumps[jumps.length - 1] = LibraryJump(
          key: key,
          offset: last.offset,
          count: last.count + 1,
        );
      } else {
        jumps.add(LibraryJump(key: key, offset: i, count: 1));
      }
    }
    return LibraryJumpIndex(
      kind: byName ? LibraryJumpKind.letter : LibraryJumpKind.month,
      jumps: jumps,
      total: names.length,
    );
  }

  /// As the core's `jump_from`.
  @override
  LibraryJump? libraryJumpFrom(
    LibraryJumpIndex index,
    int position, {
    required bool forward,
  }) {
    final jumps = index.jumps;
    if (jumps.isEmpty) return null;
    var current = jumps.lastIndexWhere((j) => j.offset <= position);
    if (current < 0) current = 0;
    if (forward) {
      return current + 1 < jumps.length ? jumps[current + 1] : null;
    }
    if (current > 0) return jumps[current - 1];
    return jumps.first.offset < position ? jumps.first : null;
  }

  @override
  Future<List<LibraryRow>> libraryRows(LibraryQuery query) async {
    calls.add('libraryRows');
    final all = select(query);
    LibraryQuery narrow({bool? played, bool installed = false}) => LibraryQuery(
      platformId: query.platformId,
      collectionId: query.collectionId,
      search: query.search,
      installedOnly: installed || query.installedOnly,
      favoritesOnly: query.favoritesOnly,
      played: played ?? query.played,
      genre: query.genre,
      sort: played == true ? LibrarySort.lastPlayed : query.sort,
      reverse: played == true ? false : query.reverse,
    );
    final played = narrow(played: true);
    final installed = narrow(installed: true);
    return [
      for (final (kind, q) in [
        (const LibraryRowKind.continuePlaying(), played),
        (const LibraryRowKind.installed(), installed),
      ])
        if (select(q).isNotEmpty)
          LibraryRow(kind: kind, query: q, total: select(q).length),
      LibraryRow(
        kind: const LibraryRowKind.all(),
        query: query,
        total: all.length,
      ),
    ];
  }

  @override
  Future<GameSummary> gameSummary(int gameId) async {
    calls.add('gameSummary $gameId');
    final g = _game(gameId);
    return GameSummary(
      tile: g,
      summary: 'About ${g.name}.',
      releaseYear: 1993,
      genres: genres[gameId] ?? const [],
      playtimeMinutes: g.lastPlayed == null ? 0 : 75,
      save: g.sync_,
      saveSlots: g.install is InstallStatus_Installed ? 1 : 0,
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

  // downloads, pause, resume, cancel, uninstall, reorder and storage:
  // FakeDownloads.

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
  Future<SettingsModel> settings() async => SettingsModel(
    serverUrl: paired ? 'https://romm.example' : null,
    username: paired ? 'player1' : null,
    deviceName: deviceName,
    libraryRoots: roots,
    emulators: emulators,
    statesMode: 'all',
  );

  /// What Settings and the Emulators step list (none unless a test
  /// adds some).
  List<EmulatorInfo> emulators = const [];

  @override
  Future<void> addLibraryRoot(String path) async {
    calls.add('addLibraryRoot $path');
  }

  @override
  Future<List<EmulatorInfo>> rescanEmulators() async {
    calls.add('rescanEmulators');
    return emulators;
  }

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

  // ---------- Home ----------

  /// Home as a scripted three-row layout. Edits are recorded in [calls] and
  /// applied simply (a nudge swaps with an equal tile or moves into a free
  /// cell); the real rules are the core's and are tested there.
  late HomeLayoutModel homeModel = initialHome();
  final List<HomeLayoutModel> homeUndoSteps = [];

  static HomeFolder _folder(
    LibraryQuery query,
    int count, {
    String? name,
    String? slug,
    int? color,
  }) => HomeFolder(
    name: name,
    slug: slug,
    color: color,
    count: count,
    query: query,
  );

  static LibraryQuery _query({
    int? platformId,
    int? collectionId,
    bool favoritesOnly = false,
    bool? played,
    LibrarySort sort = LibrarySort.name,
  }) => LibraryQuery(
    platformId: platformId,
    collectionId: collectionId,
    installedOnly: false,
    favoritesOnly: favoritesOnly,
    played: played,
    sort: sort,
    reverse: false,
  );

  static HomeTile homeTile(
    String id,
    HomeTileRef ref,
    int col,
    int row,
    HomeTileSize size,
    HomeTileContent content, {
    HomeTileSize? next,
  }) => HomeTile(
    id: id,
    tile: ref,
    col: col,
    row: row,
    width: size == HomeTileSize.oneByOne ? 1 : 2,
    height: size == HomeTileSize.twoByTwo ? 2 : 1,
    size: size,
    nextSize: next,
    content: content,
  );

  HomeTile _gameTile(int id, int col, int row) => homeTile(
    'game/$id',
    HomeTileRef.game(gameId: id),
    col,
    row,
    HomeTileSize.oneByOne,
    HomeTileContent.game(game: _game(id)),
    next: HomeTileSize.twoByOne,
  );

  HomeLayoutModel initialHome({
    HomeSizeClass sizeClass = HomeSizeClass.desktop,
  }) => HomeLayoutModel(
    sizeClass: sizeClass,
    zoom: 4,
    rows: 3,
    scrollMode: HomeScrollMode.continuous,
    pageColumns: 6,
    columns: 6,
    edited: false,
    canUndo: false,
    tiles: [
      homeTile(
        'widget/continue_playing',
        const HomeTileRef.widget(widget: HomeWidgetKind.continuePlaying),
        0,
        0,
        HomeTileSize.twoByTwo,
        HomeTileContent.widget(
          widget: HomeWidget.continuePlaying(game: _game(100)),
        ),
        next: HomeTileSize.twoByOne,
      ),
      homeTile(
        'platform/2',
        const HomeTileRef.platform(platformId: 2),
        0,
        2,
        HomeTileSize.oneByOne,
        HomeTileContent.folder(
          folder: _folder(
            _query(platformId: 2),
            3,
            name: 'Super Nintendo',
            slug: 'snes',
            color: 0xFF7A5CFF,
          ),
        ),
      ),
      homeTile(
        'platform/1',
        const HomeTileRef.platform(platformId: 1),
        1,
        2,
        HomeTileSize.oneByOne,
        HomeTileContent.folder(
          folder: _folder(
            _query(platformId: 1),
            2,
            name: 'NES',
            slug: 'nes',
            color: 0xFFE5484D,
          ),
        ),
      ),
      _gameTile(105, 2, 0),
      _gameTile(106, 2, 1),
      homeTile(
        'smart/favorites',
        const HomeTileRef.smartFolder(folder: HomeSmartFolder.favorites),
        3,
        0,
        HomeTileSize.oneByOne,
        HomeTileContent.folder(folder: _folder(_query(favoritesOnly: true), 1)),
      ),
      homeTile(
        'smart/recently_added',
        const HomeTileRef.smartFolder(folder: HomeSmartFolder.recentlyAdded),
        3,
        1,
        HomeTileSize.oneByOne,
        HomeTileContent.folder(
          folder: _folder(_query(sort: LibrarySort.recentlyAdded), 5),
        ),
      ),
      homeTile(
        'widget/recently_played',
        const HomeTileRef.widget(widget: HomeWidgetKind.recentlyPlayed),
        4,
        0,
        HomeTileSize.twoByOne,
        HomeTileContent.widget(
          widget: HomeWidget.recentlyPlayed(
            games: [_game(105), _game(106)],
            query: _query(played: true, sort: LibrarySort.lastPlayed),
          ),
        ),
        next: HomeTileSize.twoByTwo,
      ),
      homeTile(
        'widget/downloads',
        const HomeTileRef.widget(widget: HomeWidgetKind.downloads),
        4,
        1,
        HomeTileSize.twoByOne,
        HomeTileContent.widget(widget: const HomeWidget.downloads(active: 0)),
        next: HomeTileSize.oneByOne,
      ),
    ],
  );

  HomeLayoutModel _setHome(
    List<HomeTile> tiles, {
    bool edited = true,
    int? zoom,
    int? rows,
    HomeScrollMode? mode,
  }) {
    homeUndoSteps.add(homeModel);
    final cols = tiles.fold<int>(
      0,
      (m, t) => t.col + t.width > m ? t.col + t.width : m,
    );
    final h = homeModel;
    return homeModel = HomeLayoutModel(
      sizeClass: h.sizeClass,
      zoom: zoom ?? h.zoom,
      rows: rows ?? h.rows,
      scrollMode: mode ?? h.scrollMode,
      pageColumns: h.pageColumns,
      columns: cols,
      edited: edited,
      canUndo: true,
      tiles: tiles,
    );
  }

  HomeTile _at(HomeTile t, int col, int row) =>
      homeTile(t.id, t.tile, col, row, t.size, t.content, next: t.nextSize);

  @override
  HomeSizeClass homeSizeClass(HomeDeviceKind device, double shortestSide) =>
      device == HomeDeviceKind.desktop
      ? HomeSizeClass.desktop
      : shortestSide < 600
      ? HomeSizeClass.handheld
      : HomeSizeClass.tablet;

  @override
  Future<HomeLayoutModel> homeLayout(HomeSizeClass sizeClass) async {
    calls.add('homeLayout ${sizeClass.name}');
    return homeModel;
  }

  @override
  Future<HomeLayoutModel> homeEdit(
    HomeSizeClass sizeClass,
    HomeEdit edit, {
    bool continues = false,
  }) async {
    final tiles = [...homeModel.tiles];
    int index(String id) => tiles.indexWhere((t) => t.id == id);
    switch (edit) {
      case HomeEdit_Nudge(:final tileId, :final direction):
        calls.add('homeEdit nudge $tileId ${direction.name} $continues');
        final i = index(tileId);
        final t = tiles[i];
        final (dc, dr) = switch (direction) {
          HomeDirection.left => (-1, 0),
          HomeDirection.right => (1, 0),
          HomeDirection.up => (0, -1),
          HomeDirection.down => (0, 1),
        };
        final col = t.col + dc;
        final row = t.row + dr;
        if (col < 0 || row < 0 || row + t.height > homeModel.rows) break;
        final j = tiles.indexWhere(
          (o) => o.col == col && o.row == row && o.size == t.size,
        );
        if (j >= 0) tiles[j] = _at(tiles[j], t.col, t.row);
        tiles[i] = _at(t, col, row);
      case HomeEdit_Move(:final tileId, :final col, :final row):
        calls.add('homeEdit move $tileId $col $row $continues');
        final i = index(tileId);
        tiles[i] = _at(tiles[i], col, row);
      case HomeEdit_Resize(:final tileId, :final size):
        calls.add('homeEdit resize $tileId ${size.name}');
        final t = tiles[index(tileId)];
        tiles[index(tileId)] = homeTile(
          t.id,
          t.tile,
          t.col,
          t.row,
          size,
          t.content,
        );
      case HomeEdit_Remove(:final tileId):
        calls.add('homeEdit remove $tileId');
        tiles.removeAt(index(tileId));
      case HomeEdit_Add(:final tile, :final near):
        final what = switch (tile) {
          HomeTileRef_SmartFolder(:final folder) => 'smart/${folder.name}',
          HomeTileRef_Widget(:final widget) => 'widget/${widget.name}',
          HomeTileRef_Game(:final gameId) => 'game/$gameId',
          HomeTileRef_Platform(:final platformId) => 'platform/$platformId',
          HomeTileRef_Collection(:final collectionId) =>
            'collection/$collectionId',
        };
        calls.add('homeEdit add $what near ${near?.col},${near?.row}');
        tiles.add(
          homeTile(
            what,
            tile,
            homeModel.columns,
            0,
            HomeTileSize.oneByOne,
            HomeTileContent.folder(folder: _folder(_query(played: false), 2)),
          ),
        );
    }
    return _setHome(tiles);
  }

  @override
  Future<HomeLayoutModel> homeUndo(HomeSizeClass sizeClass) async {
    calls.add('homeUndo');
    if (homeUndoSteps.isNotEmpty) homeModel = homeUndoSteps.removeLast();
    return homeModel;
  }

  @override
  Future<HomeLayoutModel> homeSetZoom(HomeSizeClass sizeClass, int zoom) async {
    calls.add('homeSetZoom $zoom');
    return _setHome(
      homeModel.tiles,
      edited: homeModel.edited,
      zoom: zoom,
      rows: 7 - zoom,
    );
  }

  @override
  Future<HomeLayoutModel> homeSetScrollMode(
    HomeSizeClass sizeClass,
    HomeScrollMode mode,
  ) async {
    calls.add('homeSetScrollMode ${mode.name}');
    return _setHome(homeModel.tiles, edited: homeModel.edited, mode: mode);
  }

  @override
  Future<HomeLayoutModel> homeReset(HomeSizeClass sizeClass) async {
    calls.add('homeReset');
    return _setHome(initialHome().tiles, edited: false);
  }

  @override
  Future<HomeAddOptions> homeAddOptions(
    HomeSizeClass sizeClass, {
    String? search,
  }) async {
    calls.add('homeAddOptions $search');
    bool on(String id) => homeModel.tiles.any((t) => t.id == id);
    HomeAddItem smart(HomeSmartFolder f, String id) => HomeAddItem(
      tile: HomeTileRef.smartFolder(folder: f),
      onHome: on(id),
      content: HomeTileContent.folder(folder: _folder(_query(), 1)),
    );
    return HomeAddOptions(
      widgets: [
        HomeAddItem(
          tile: const HomeTileRef.widget(widget: HomeWidgetKind.clock),
          onHome: on('widget/clock'),
          content: const HomeTileContent.widget(widget: HomeWidget.clock()),
        ),
      ],
      smartFolders: [
        smart(HomeSmartFolder.favorites, 'smart/favorites'),
        smart(HomeSmartFolder.neverPlayed, 'smart/never_played'),
      ],
      platforms: const [],
      collections: const [],
      games: [
        for (final g in games)
          if (search == null ||
              g.name.toLowerCase().contains(search.toLowerCase()))
            HomeAddItem(
              tile: HomeTileRef.game(gameId: g.id),
              onHome: on('game/${g.id}'),
              content: HomeTileContent.game(game: g),
            ),
      ],
    );
  }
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
