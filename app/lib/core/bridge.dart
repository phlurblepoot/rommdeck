import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show Int64List;

import '../src/rust/api/app.dart' as core;
import '../src/rust/api/downloads.dart' as dl;
import '../src/rust/api/downloads.dart';
import '../src/rust/api/game.dart' as game;
import '../src/rust/api/game.dart';
import '../src/rust/api/home.dart' as home;
import '../src/rust/api/home.dart';
import '../src/rust/api/library.dart' as shelves;
import '../src/rust/api/library.dart';
import '../src/rust/api/search.dart' as finder;
import '../src/rust/api/search.dart';
import '../src/rust/api/setup.dart' as setup;
import '../src/rust/api/setup.dart';
import '../src/rust/api/shell.dart' as shell;
import '../src/rust/api/shell.dart';
import '../src/rust/api/theme.dart' as theme;
import '../src/rust/api/theme.dart';
import '../src/rust/api/types.dart';

export '../src/rust/api/downloads.dart';
export '../src/rust/api/game.dart';
export '../src/rust/api/home.dart';
export '../src/rust/api/library.dart';
export '../src/rust/api/search.dart'
    show SearchFilters, SearchMatch, SearchResults;
export '../src/rust/api/setup.dart'
    show
        FirstSyncStatus,
        OnboardingStatus,
        OnboardingStep,
        RenameResult,
        RetroArchCheckInfo,
        RetroArchSaveStatus,
        RetroArchSaveStatus_Confirmed,
        RetroArchSaveStatus_NotInstalled,
        RetroArchSaveStatus_NotNeeded,
        RetroArchSaveStatus_Private,
        RetroArchSaveStatus_Shared,
        RetroArchSaveStatus_Unknown,
        RetroArchSaveStatus_Unreadable,
        RootCheckInfo,
        RootProblemKind;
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

  // ---------- The game page (design 05 §5.4) ----------

  /// The Info tab's facts and the header's play times (here and RomM's
  /// total). Read after [gameDetail], which asks the server once per run.
  Future<GameFacts> gameFacts(int gameId);

  /// The Saves tab: every slot's versions with what the vault keeps them
  /// for and whether they can be restored, and open conflicts.
  Future<SaveHistory> saveHistory(int gameId);

  /// Restore a version: it becomes the current save and syncs as a change
  /// made here; the replaced save stays in the history.
  Future<RestoreSaveResult> restoreSave(int versionId);

  /// Pin (kept whatever the retention) or unpin a version.
  Future<PinSaveResult> pinSave(int versionId, {required bool pinned});

  /// Copies a version into [destDir]; returns the file's path.
  Future<String> exportSave(int versionId, String destDir);

  /// This device's sessions, totals and the last [weeks] weeks' minutes,
  /// in the time zone [utcOffsetMinutes] says.
  Future<GameActivity> gameActivity(
    int gameId, {
    required int utcOffsetMinutes,
    int weeks = 12,
  });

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

  // ---------- The Downloads page (design 05 §5.5) ----------

  /// Moves a waiting download to [position] among the waiting ones (0
  /// starts next); returns the queue afterwards.
  Future<List<DownloadItem>> downloadMove(int gameId, int position);

  /// Installed games by library folder, with sizes and free space.
  Future<StorageOverview> storageOverview();

  /// "Free up space": installs, the one untouched longest first.
  Future<List<InstalledGame>> freeUpCandidates();

  /// Uninstalls several games; says what was freed.
  Future<UninstallReport> uninstallGames(List<int> gameIds);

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

  /// Frame-time measurement (09 §9.6 item 12): frames drawn on one page.
  /// The core logs a line when a page is left and every 10 s of frames on
  /// one; returns the overlay's numbers (synchronous: pure bookkeeping).
  LiveFrameTimes? recordPageFrames(PageFrames frames);

  /// The page was left with no frames after it: log its visit now.
  void endPageFrames();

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

  // ---------- Search (design 05 §5.5) ----------

  /// Ranked games (paged), plus matching platforms and collections on the
  /// first page. Empty text gives nothing.
  Future<SearchResults> search(
    String text,
    SearchFilters filters, {
    int offset = 0,
    int limit = 48,
  });

  /// Recent searches, newest first (the keyboard's suggestions row).
  Future<List<String>> searchRecent();

  /// Remember a search that was used; returns the recent searches.
  Future<List<String>> searchRemember(String text);
  Future<void> searchClearRecent();

  // ---------- Onboarding and setup (design 05 §5.5, 02 §2.3, §2.5) ----------

  /// The wizard's steps, in order (synchronous). Displays waits for M3.
  List<OnboardingStep> onboardingSteps();

  /// Where onboarding opens at start-up (null for Home), and whether it
  /// has finished once (pairing again then goes straight to Home).
  Future<OnboardingStatus> onboardingStatus();

  /// The wizard reached Home.
  Future<void> onboardingFinish();

  /// The first library sync's progress (the First sync step).
  Future<FirstSyncStatus> firstSyncStatus();

  /// Stops the pairing in progress; a late answer is dropped.
  Future<bool> pairCancel();

  /// The folder onboarding proposes (the OS default, or the one in use).
  Future<RootCheckInfo> libraryRootProposal({bool? allFilesAccess});

  /// Is [path] usable for games: writable, readable by emulators, space.
  Future<RootCheckInfo> checkLibraryRoot(String path, {bool? allFilesAccess});

  /// Use [path] for new downloads (created, added, made the default).
  Future<RootCheckInfo> useLibraryRoot(String path, {bool? allFilesAccess});

  /// The library folder new downloads go to.
  Future<int?> defaultLibraryRoot();
  Future<void> setDefaultLibraryRoot(int rootId);

  /// Android: where RetroArch keeps saves (proposal P11).
  Future<RetroArchCheckInfo> retroarchCheck();

  /// Android: the user moved RetroArch's saves to the suggested folder.
  Future<RetroArchCheckInfo> retroarchConfirmSaves();

  /// Renames this device here and in RomM.
  Future<RenameResult> renameDevice(String name);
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
  Future<GameFacts> gameFacts(int gameId) => game.gameFacts(gameId: gameId);

  @override
  Future<SaveHistory> saveHistory(int gameId) =>
      game.saveHistory(gameId: gameId);

  @override
  Future<RestoreSaveResult> restoreSave(int versionId) =>
      game.restoreSave(versionId: versionId);

  @override
  Future<PinSaveResult> pinSave(int versionId, {required bool pinned}) =>
      game.pinSave(versionId: versionId, pinned: pinned);

  @override
  Future<String> exportSave(int versionId, String destDir) =>
      game.exportSave(versionId: versionId, destDir: destDir);

  @override
  Future<GameActivity> gameActivity(
    int gameId, {
    required int utcOffsetMinutes,
    int weeks = 12,
  }) => game.gameActivity(
    gameId: gameId,
    utcOffsetMinutes: utcOffsetMinutes,
    weeks: weeks,
  );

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
  Future<List<DownloadItem>> downloadMove(int gameId, int position) =>
      dl.downloadMove(gameId: gameId, position: position);

  @override
  Future<StorageOverview> storageOverview() => dl.storageOverview();

  @override
  Future<List<InstalledGame>> freeUpCandidates() => dl.freeUpCandidates();

  @override
  Future<UninstallReport> uninstallGames(List<int> gameIds) =>
      dl.uninstallGames(gameIds: Int64List.fromList(gameIds));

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
  LiveFrameTimes? recordPageFrames(PageFrames frames) =>
      theme.recordPageFrames(frames: frames);

  @override
  void endPageFrames() => theme.endPageFrames();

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

  @override
  Future<SearchResults> search(
    String text,
    SearchFilters filters, {
    int offset = 0,
    int limit = 48,
  }) =>
      finder.search(text: text, filters: filters, offset: offset, limit: limit);

  @override
  Future<List<String>> searchRecent() => finder.searchRecent();

  @override
  Future<List<String>> searchRemember(String text) =>
      finder.searchRemember(text: text);

  @override
  Future<void> searchClearRecent() => finder.searchClearRecent();

  @override
  List<OnboardingStep> onboardingSteps() => setup.onboardingSteps();

  @override
  Future<OnboardingStatus> onboardingStatus() => setup.onboardingStatus();

  @override
  Future<void> onboardingFinish() => setup.onboardingFinish();

  @override
  Future<FirstSyncStatus> firstSyncStatus() => setup.firstSyncStatus();

  @override
  Future<bool> pairCancel() => setup.pairCancel();

  @override
  Future<RootCheckInfo> libraryRootProposal({bool? allFilesAccess}) =>
      setup.libraryRootProposal(allFilesAccess: allFilesAccess);

  @override
  Future<RootCheckInfo> checkLibraryRoot(String path, {bool? allFilesAccess}) =>
      setup.checkLibraryRoot(path: path, allFilesAccess: allFilesAccess);

  @override
  Future<RootCheckInfo> useLibraryRoot(String path, {bool? allFilesAccess}) =>
      setup.useLibraryRoot(path: path, allFilesAccess: allFilesAccess);

  @override
  Future<int?> defaultLibraryRoot() => setup.defaultLibraryRoot();

  @override
  Future<void> setDefaultLibraryRoot(int rootId) =>
      setup.setDefaultLibraryRoot(rootId: rootId);

  @override
  Future<RetroArchCheckInfo> retroarchCheck() => setup.retroarchCheck();

  @override
  Future<RetroArchCheckInfo> retroarchConfirmSaves() =>
      setup.retroarchConfirmSaves();

  @override
  Future<RenameResult> renameDevice(String name) =>
      setup.renameDevice(name: name);
}
