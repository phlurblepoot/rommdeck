import '../src/rust/api/app.dart' as core;
import '../src/rust/api/home.dart' as home;
import '../src/rust/api/home.dart';
import '../src/rust/api/theme.dart' as theme;
import '../src/rust/api/theme.dart';
import '../src/rust/api/types.dart';

export '../src/rust/api/home.dart';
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
