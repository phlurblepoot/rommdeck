import '../src/rust/api/app.dart' as core;
import '../src/rust/api/types.dart';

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
  Future<HomeModel> home();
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
  Future<HomeModel> home() => core.home();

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
}
