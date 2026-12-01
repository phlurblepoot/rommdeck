import '../src/rust/api/app.dart' as core;
import '../src/rust/api/home.dart' as home;
import '../src/rust/api/home.dart';
import '../src/rust/api/library.dart' as shelves;
import '../src/rust/api/library.dart';
import '../src/rust/api/shell.dart' as shell;
import '../src/rust/api/shell.dart';
import '../src/rust/api/theme.dart' as theme;
import '../src/rust/api/theme.dart';
import '../src/rust/api/types.dart';

export '../src/rust/api/home.dart';
export '../src/rust/api/library.dart';
export '../src/rust/api/shell.dart';
export '../src/rust/api/theme.dart';
export '../src/rust/api/types.dart';

/// Everything the UI asks of the Rust core, behind an interface so widget
/// tests can inject a fake. The app uses [RustBridge].
abstract interface class RommBridge {
  Future<AppStatus> start(StartConfig config);
  Future<AppStatus> status();

  /// The app's single event stream. Implementations subscribe to the core once
  /// and return the same broadcast stream on every call.
  Stream<AppEvent> events();

  Future<ServerCheck> pairCheckServer(String url);
  Future<PairingCode> pairStart(String url);
  Future<PairState> pairPoll();
  Future<AppStatus> pairWithToken(String url, String token);
  Future<void> signOut();

  Future<void> libraryRefresh();
  Future<List<PlatformTile>> platforms();
  Future<LibraryPage> libraryPage(LibraryQuery query, int offset, int limit);
  Future<GameDetail> gameDetail(int gameId);
  Future<void> setFavorite(int gameId, bool favorite);

  // ---------- Library pages (design 05 §5.3) ----------

  /// All games, the smart folders and the collections, with counts.
  Future<LibraryFolders> libraryFolders();

  /// Where L3/R3 can jump to in the list [query] gives.
  Future<LibraryJumpIndex> libraryJumpIndex(LibraryQuery query);

  /// Where a jump from list position [position] lands (synchronous: pure
  /// logic in the core). Null when there is nowhere to go.
  LibraryJump? libraryJumpFrom(
    LibraryJumpIndex index,
    int position, {
    required bool forward,
  });

  /// The rows layout's rows for a page whose games [query] lists.
  Future<List<LibraryRow>> libraryRows(LibraryQuery query);

  /// The list layout's details pane: summary, play time and save status,
  /// read on this device only.
  Future<GameSummary> gameSummary(int gameId);

  Future<void> downloadGame(int gameId, {required bool playWhenReady});
  Future<List<DownloadItem>> downloads();
  Future<void> downloadPause(int gameId);
  Future<void> downloadResume(int gameId);
  Future<void> downloadCancel(int gameId);
  Future<void> uninstallGame(int gameId);

  Future<PlayOutcome> playGame(int gameId, {bool skipSync = false});
  Future<PlayOutcome> resolveConflict(int conflictId, ConflictChoiceDto choice);
  Future<List<ConflictInfo>> pendingConflicts();

  Future<SettingsModel> settings();
  Future<void> addLibraryRoot(String path);
  Future<List<EmulatorInfo>> rescanEmulators();

  /// Point RommDeck at an emulator by hand: an executable path on desktop.
  Future<void> setEmulatorLocation(String emulatorId, String location);

  /// Writes `RommDeck-diagnostics-<UTC time>.zip` (logs and a summary, with
  /// tokens, server addresses and the home folder hidden) into [destDir];
  /// returns its path.
  Future<String> exportDiagnostics(String destDir);

  /// Android, which has no folder picker: where [exportDiagnostics] writes.
  /// Null when there is nowhere the user can reach.
  Future<String?> androidExportFolder({
    required bool allFilesAccess,
    String? appFilesDir,
  });

  // ---------- Shell (design 05 §5.1, §5.5) ----------

  /// Battery and network now. Changes arrive as `AppEvent.deviceStatusChanged`.
  Future<DeviceStatus> deviceStatus();

  /// The controller in use (synchronous). Changes arrive as
  /// `AppEvent.controllerChanged`.
  ControllerStatus controllerStatus();

  /// Every action's glyph on a [family] pad (synchronous: pure logic in the
  /// core), with the Nintendo layout's A/B and X/Y swap.
  List<ButtonGlyph> buttonGlyphs(
    ControllerFamily family, {
    required bool nintendoLayout,
  });

  /// The hints to show of those [offered], in order (synchronous).
  List<NavAction> visibleHints(ButtonHintsPref mode, List<NavAction> offered);

  /// The Sync center: waiting saves, open conflicts, the last sync per game.
  Future<SyncOverview> syncOverview();

  /// "Sync now"; returns the Sync center afterwards.
  Future<SyncOverview> syncNow();

  /// Answers a stored conflict without launching the game.
  Future<void> resolveSyncConflict(int conflictId, ConflictChoiceDto choice);

  // ---------- Appearance (design 05 §5.7–5.10, 07 §7.2) ----------

  /// The stored interface preferences.
  Future<UiPreferences> uiPreferences();

  /// Stores the preferences; returns what was stored (made valid).
  Future<UiPreferences> setUiPreferences(UiPreferences prefs);

  /// Remembers the layout chosen on one library page; null forgets it.
  Future<void> setPageLayout(String page, String? layout);

  /// The design tokens for light or dark, preferences applied.
  Future<ThemeTokens> themeTokens({required bool dark});

  Future<PerformanceStatus> performanceStatus();

  /// One window of frame times from the frame monitor.
  Future<PerformanceStatus> reportFrameTimes(FrameSample sample);

  /// The first-run benchmark's frame times.
  Future<BenchmarkResult> recordBenchmark(FrameSample sample);

  /// Frames the monitor collects before it reports.
  int frameWindowSize();

  /// RommDeck's built-in themes, the default first.
  List<ThemeInfo> builtinThemes();

  // ---------- Home (design 05 §5.2) ----------

  /// This device's Home size class (synchronous: pure logic in the core).
  HomeSizeClass homeSizeClass(HomeDeviceKind device, double shortestSide);

  /// The size class's Home; the first-run layout the first time.
  Future<HomeLayoutModel> homeLayout(HomeSizeClass sizeClass);

  /// Apply an edit; [continues] joins it to the previous undo step.
  Future<HomeLayoutModel> homeEdit(
    HomeSizeClass sizeClass,
    HomeEdit edit, {
    bool continues = false,
  });
  Future<HomeLayoutModel> homeUndo(HomeSizeClass sizeClass);
  Future<HomeLayoutModel> homeSetZoom(HomeSizeClass sizeClass, int zoom);
  Future<HomeLayoutModel> homeSetScrollMode(
    HomeSizeClass sizeClass,
    HomeScrollMode mode,
  );
  Future<HomeLayoutModel> homeReset(HomeSizeClass sizeClass);

  /// What the add picker offers, with games matching [search].
  Future<HomeAddOptions> homeAddOptions(
    HomeSizeClass sizeClass, {
    String? search,
  });
}

/// The real bridge: forwards to the generated flutter_rust_bridge functions.
class RustBridge implements RommBridge {
  Stream<AppEvent>? _events;

  @override
  Future<AppStatus> start(StartConfig config) => core.appStart(config: config);

  @override
  Future<AppStatus> status() => core.appStatus();

  @override
  Stream<AppEvent> events() => _events ??= core.appEvents().asBroadcastStream();

  @override
  Future<ServerCheck> pairCheckServer(String url) =>
      core.pairCheckServer(url: url);

  @override
  Future<PairingCode> pairStart(String url) => core.pairStart(url: url);

  @override
  Future<PairState> pairPoll() => core.pairPoll();

  @override
  Future<AppStatus> pairWithToken(String url, String token) =>
      core.pairWithToken(url: url, token: token);

  @override
  Future<void> signOut() => core.signOut();

  @override
  Future<void> libraryRefresh() => core.libraryRefresh();

  @override
  @override
  Future<List<PlatformTile>> platforms() => core.platforms();

  @override
  Future<LibraryPage> libraryPage(LibraryQuery query, int offset, int limit) =>
      core.libraryPage(query: query, offset: offset, limit: limit);

  @override
  Future<GameDetail> gameDetail(int gameId) => core.gameDetail(gameId: gameId);

  @override
  Future<void> setFavorite(int gameId, bool favorite) =>
      core.setFavorite(gameId: gameId, favorite: favorite);

  @override
  Future<LibraryFolders> libraryFolders() => shelves.libraryFolders();

  @override
  Future<LibraryJumpIndex> libraryJumpIndex(LibraryQuery query) =>
      shelves.libraryJumpIndex(query: query);

  @override
  LibraryJump? libraryJumpFrom(
    LibraryJumpIndex index,
    int position, {
    required bool forward,
  }) => shelves.libraryJumpFrom(
    index: index,
    position: position,
    forward: forward,
  );

  @override
  Future<List<LibraryRow>> libraryRows(LibraryQuery query) =>
      shelves.libraryRows(query: query);

  @override
  Future<GameSummary> gameSummary(int gameId) =>
      shelves.gameSummary(gameId: gameId);

  @override
  Future<void> downloadGame(int gameId, {required bool playWhenReady}) =>
      core.downloadGame(gameId: gameId, playWhenReady: playWhenReady);

  @override
  Future<List<DownloadItem>> downloads() => core.downloads();

  @override
  Future<void> downloadPause(int gameId) => core.downloadPause(gameId: gameId);

  @override
  Future<void> downloadResume(int gameId) =>
      core.downloadResume(gameId: gameId);

  @override
  Future<void> downloadCancel(int gameId) =>
      core.downloadCancel(gameId: gameId);

  @override
  Future<void> uninstallGame(int gameId) => core.uninstallGame(gameId: gameId);

  @override
  Future<PlayOutcome> playGame(int gameId, {bool skipSync = false}) =>
      core.playGame(
        gameId: gameId,
        options: PlayOptions(skipSync: skipSync),
      );

  @override
  Future<PlayOutcome> resolveConflict(
    int conflictId,
    ConflictChoiceDto choice,
  ) => core.resolveConflict(conflictId: conflictId, choice: choice);

  @override
  Future<List<ConflictInfo>> pendingConflicts() => core.pendingConflicts();

  @override
  Future<SettingsModel> settings() => core.settings();

  @override
  Future<void> addLibraryRoot(String path) => core.addLibraryRoot(path: path);

  @override
  Future<List<EmulatorInfo>> rescanEmulators() => core.rescanEmulators();

  @override
  Future<void> setEmulatorLocation(String emulatorId, String location) =>
      core.setEmulatorLocation(emulatorId: emulatorId, location: location);

  @override
  Future<String> exportDiagnostics(String destDir) =>
      core.exportDiagnostics(destDir: destDir);

  @override
  Future<String?> androidExportFolder({
    required bool allFilesAccess,
    String? appFilesDir,
  }) => core.androidExportFolder(
    allFilesAccess: allFilesAccess,
    appFilesDir: appFilesDir,
  );

  @override
  Future<DeviceStatus> deviceStatus() => shell.deviceStatus();

  @override
  ControllerStatus controllerStatus() => shell.controllerStatus();

  @override
  List<ButtonGlyph> buttonGlyphs(
    ControllerFamily family, {
    required bool nintendoLayout,
  }) => shell.buttonGlyphs(family: family, nintendoLayout: nintendoLayout);

  @override
  List<NavAction> visibleHints(ButtonHintsPref mode, List<NavAction> offered) =>
      shell.visibleHints(mode: mode, offered: offered);

  @override
  Future<SyncOverview> syncOverview() => shell.syncOverview();

  @override
  Future<SyncOverview> syncNow() => shell.syncNow();

  @override
  Future<void> resolveSyncConflict(int conflictId, ConflictChoiceDto choice) =>
      shell.resolveSyncConflict(conflictId: conflictId, choice: choice);

  @override
  Future<UiPreferences> uiPreferences() => theme.uiPreferences();

  @override
  Future<UiPreferences> setUiPreferences(UiPreferences prefs) =>
      theme.setUiPreferences(prefs: prefs);

  @override
  Future<void> setPageLayout(String page, String? layout) =>
      theme.setPageLayout(page: page, layout: layout);

  @override
  Future<ThemeTokens> themeTokens({required bool dark}) =>
      theme.themeTokens(dark: dark);

  @override
  Future<PerformanceStatus> performanceStatus() => theme.performanceStatus();

  @override
  Future<PerformanceStatus> reportFrameTimes(FrameSample sample) =>
      theme.reportFrameTimes(sample: sample);

  @override
  Future<BenchmarkResult> recordBenchmark(FrameSample sample) =>
      theme.recordBenchmark(sample: sample);

  @override
  int frameWindowSize() => theme.frameWindowSize();

  @override
  List<ThemeInfo> builtinThemes() => theme.builtinThemes();

  @override
  HomeSizeClass homeSizeClass(HomeDeviceKind device, double shortestSide) =>
      home.homeSizeClass(device: device, shortestSide: shortestSide);

  @override
  Future<HomeLayoutModel> homeLayout(HomeSizeClass sizeClass) =>
      home.homeLayout(sizeClass: sizeClass);

  @override
  Future<HomeLayoutModel> homeEdit(
    HomeSizeClass sizeClass,
    HomeEdit edit, {
    bool continues = false,
  }) => home.homeEdit(sizeClass: sizeClass, edit: edit, continues: continues);

  @override
  Future<HomeLayoutModel> homeUndo(HomeSizeClass sizeClass) =>
      home.homeUndo(sizeClass: sizeClass);

  @override
  Future<HomeLayoutModel> homeSetZoom(HomeSizeClass sizeClass, int zoom) =>
      home.homeSetZoom(sizeClass: sizeClass, zoom: zoom);

  @override
  Future<HomeLayoutModel> homeSetScrollMode(
    HomeSizeClass sizeClass,
    HomeScrollMode mode,
  ) => home.homeSetScrollMode(sizeClass: sizeClass, mode: mode);

  @override
  Future<HomeLayoutModel> homeReset(HomeSizeClass sizeClass) =>
      home.homeReset(sizeClass: sizeClass);

  @override
  Future<HomeAddOptions> homeAddOptions(
    HomeSizeClass sizeClass, {
    String? search,
  }) => home.homeAddOptions(sizeClass: sizeClass, search: search);
}
