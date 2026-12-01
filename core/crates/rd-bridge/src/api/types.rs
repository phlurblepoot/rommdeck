//! Data types that cross the bridge. They are read models shaped for screens
//! (design 01 §1.4), not database rows. flutter_rust_bridge generates a Dart
//! class for each.

/// Passed by the Flutter host at start-up.
#[derive(Debug, Clone)]
pub struct StartConfig {
    /// Private app-data folder (database, caches, vault, logs).
    pub data_dir: String,
    /// Suggested default folder for downloaded games.
    pub default_library_dir: String,
    /// Serve built-in sample data instead of a real server (UI development, screenshots, tests).
    pub demo_mode: bool,
}

#[derive(Debug, Clone)]
pub struct AppStatus {
    pub paired: bool,
    pub server_url: Option<String>,
    pub username: Option<String>,
    pub server_version: Option<String>,
    pub online: bool,
    /// The first library sync has finished at least once.
    pub library_ready: bool,
    pub demo_mode: bool,
    /// The status bar's sync indicator (design 05 §5.1).
    pub sync: SyncState,
    /// Games whose saves wait to upload (or to retry a transfer).
    pub sync_waiting: u32,
    /// Games with an open save conflict.
    pub sync_conflicts: u32,
}

/// The status bar's sync indicator. Conflict shows first, then Offline (no
/// server), then Syncing, then Waiting (saves not on the server yet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    Synced,
    Syncing,
    Waiting,
    Offline,
    Conflict,
}

// ---------- Pairing ----------

#[derive(Debug, Clone)]
pub struct ServerCheck {
    pub url: String,
    pub version: String,
    /// Meets the minimum version (RomM 5.4).
    pub supported: bool,
    /// RomM 5.5+ channel/snapshot save sync is available.
    pub save_sync_v2: bool,
    /// Human-readable problem, when `supported` is false.
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PairingCode {
    /// Short code shown in large type, e.g. "K7QD-M2XP".
    pub user_code: String,
    /// Full URL to encode in the QR code.
    pub verification_url: String,
    pub expires_in_secs: u32,
    pub interval_secs: u32,
}

#[derive(Debug, Clone)]
pub enum PairState {
    Pending,
    Approved {
        username: String,
    },
    Denied,
    Expired,
    Failed {
        message: String,
    },
    /// `pair_cancel` stopped the pairing while this poll ran; its answer
    /// was dropped.
    Cancelled,
}

// ---------- Library ----------

#[derive(Debug, Clone)]
pub enum InstallStatus {
    NotInstalled,
    Queued,
    Downloading {
        progress: f32,
    },
    Paused {
        progress: f32,
    },
    Installed,
    Failed {
        failure: DownloadFailure,
    },
    /// Installed earlier, but the files are gone.
    Missing,
    /// Installed, but the game was removed from the server.
    Orphaned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncBadge {
    None,
    Synced,
    Pending,
    Conflict,
    Offline,
}

#[derive(Debug, Clone)]
pub struct PlatformTile {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub game_count: u32,
    pub installed_count: u32,
    /// Local file path of the platform logo, when cached.
    pub logo_path: Option<String>,
    /// Folder colour (ARGB).
    pub color: u32,
}

#[derive(Debug, Clone)]
pub struct GameTile {
    pub id: i64,
    pub platform_id: i64,
    pub platform_slug: String,
    pub platform_name: String,
    pub name: String,
    /// Local file path of the cover thumbnail, when cached.
    pub cover_path: Option<String>,
    /// Placeholder / accent colour (ARGB) from the cover's dominant colour.
    pub color: u32,
    pub install: InstallStatus,
    pub sync: SyncBadge,
    pub favorite: bool,
    /// ISO-8601 UTC.
    pub last_played: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrarySort {
    Name,
    LastPlayed,
    RecentlyAdded,
    ReleaseDate,
}

#[derive(Debug, Clone)]
pub struct LibraryQuery {
    pub platform_id: Option<i64>,
    pub collection_id: Option<i64>,
    pub search: Option<String>,
    pub installed_only: bool,
    pub favorites_only: bool,
    /// `Some(true)`: only games played on any device; `Some(false)`: only
    /// games never played.
    pub played: Option<bool>,
    /// Only games RomM lists under this genre (`library_rows`' genre rows).
    pub genre: Option<String>,
    pub sort: LibrarySort,
    /// Reverse the sort's usual order (A–Z becomes Z–A, newest first
    /// becomes oldest first). Games with no value (never played, no
    /// release date) stay last either way.
    pub reverse: bool,
}

#[derive(Debug, Clone)]
pub struct LibraryPage {
    pub total: u32,
    pub offset: u32,
    pub items: Vec<GameTile>,
}

#[derive(Debug, Clone)]
pub struct SyncProgress {
    pub done: u32,
    pub total: u32,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct PlayerChoice {
    /// e.g. "retroarch:snes9x".
    pub player_id: String,
    pub name: String,
    pub installed: bool,
}

#[derive(Debug, Clone)]
pub struct SaveVersionInfo {
    pub id: i64,
    pub created_at: String,
    pub device: Option<String>,
    /// session | download | adopted | restore | import
    pub source: String,
    pub size: u64,
    pub is_head: bool,
    pub pinned: bool,
    pub on_server: bool,
}

#[derive(Debug, Clone)]
pub struct SaveLineInfo {
    pub slot: String,
    pub emulator: String,
    pub status: SyncBadge,
    pub last_synced: Option<String>,
    pub versions: Vec<SaveVersionInfo>,
}

#[derive(Debug, Clone)]
pub struct GameDetail {
    pub tile: GameTile,
    pub summary: Option<String>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    pub companies: Vec<String>,
    pub regions: Vec<String>,
    pub size_bytes: u64,
    pub file_count: u32,
    /// Local file path of the hero (background) art, when cached.
    pub hero_path: Option<String>,
    pub screenshot_paths: Vec<String>,
    /// Total across all devices.
    pub playtime_minutes: u32,
    pub player: Option<PlayerChoice>,
    pub saves: Vec<SaveLineInfo>,
}

// ---------- Downloads and storage ----------

/// Where a game is in the download queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Verifying,
    Extracting,
    Failed,
}

/// Why a download failed: a code the UI words in the user's language, with
/// technical detail (an OS or HTTP error, a file name) shown as it is
/// (design 05 §5.10). `rd_download::Failure`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadFailure {
    /// The server cannot be reached.
    Offline,
    /// The server answered with an error.
    Server { detail: String },
    /// The file is no longer on the server.
    NotOnServer,
    /// RomM did not accept the sign-in: reconnect, then retry.
    SignInRefused,
    /// The library folder's drive is full.
    DiskFull,
    /// Not enough free space for the game.
    NotEnoughSpace { needed: u64, available: u64 },
    /// A file could not be written.
    WriteFailed { detail: String },
    /// A file did not verify (twice): the server's checksum may be out of
    /// date, so rescan the game in RomM, then retry.
    Checksum { detail: String },
    /// An archive could not be extracted.
    ExtractFailed { detail: String },
    /// A file changed on the server: refresh the library, then retry.
    ChangedOnServer { file: String },
    /// The transfer was cut short.
    Interrupted { detail: String },
    /// Anything else (and errors stored by older builds).
    Other { detail: String },
}

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub game: GameTile,
    pub received: u64,
    pub total: u64,
    pub state: DownloadState,
    /// Why it failed, or why the last attempt of a queued download did.
    pub error: Option<DownloadFailure>,
    /// The smoothed speed of a running download, once known.
    pub bytes_per_sec: Option<u64>,
    /// Seconds left at that speed.
    pub eta_secs: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct LibraryRootInfo {
    pub id: i64,
    pub path: String,
    pub free_bytes: u64,
    pub used_by_games: u64,
}

// ---------- Playing and conflicts ----------

#[derive(Debug, Clone)]
pub struct PlayOptions {
    /// Launch without pre-launch save sync ("Play without syncing").
    pub skip_sync: bool,
}

#[derive(Debug, Clone)]
pub struct ConflictSide {
    pub device: Option<String>,
    pub time: Option<String>,
    pub playtime_minutes: Option<u32>,
    pub screenshot_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConflictInfo {
    pub id: i64,
    pub game_id: i64,
    pub game_name: String,
    pub slot: String,
    pub local: ConflictSide,
    pub server: ConflictSide,
    /// pre_launch | session_end | background
    pub context: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictChoiceDto {
    KeepMine,
    UseTheirs,
    KeepBoth,
    /// Only valid before a launch: start the game without syncing.
    PlayWithoutSync,
}

#[derive(Debug, Clone)]
pub enum PlayOutcome {
    Launched,
    /// Not installed: the UI should offer "Download and play".
    NeedsDownload,
    /// No emulator installed for this platform.
    NeedsEmulator {
        platform_name: String,
    },
    /// A save conflict must be answered first.
    Conflict {
        conflict: ConflictInfo,
    },
    Error {
        error: LaunchError,
    },
}

/// Why a game did not start: a code the UI words, with technical detail
/// shown as it is (05 §5.10). `rd_core::LaunchError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    AlreadyRunning,
    /// An earlier build installed it where emulators cannot read it:
    /// uninstall it, then download it again.
    PrivateInstall,
    /// The emulator is installed in a form this OS cannot launch.
    WrongInstall {
        emulator: String,
    },
    /// The emulator cannot open archives.
    NeedsExtraction {
        player: String,
    },
    /// A multi-disc game needs an `.m3u` playlist.
    NeedsPlaylist {
        player: String,
    },
    /// Another problem with the emulator's set-up.
    Setup {
        detail: String,
    },
    /// The launch could not be prepared or recorded.
    Prepare {
        detail: String,
    },
    /// The emulator did not start.
    StartFailed {
        detail: String,
    },
    /// Answering the save conflict failed; the game did not start.
    ConflictNotResolved {
        detail: String,
    },
}

// ---------- Settings ----------

#[derive(Debug, Clone)]
pub struct EmulatorInfo {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub location: Option<String>,
    pub platforms: Vec<String>,
    /// Setup problems, e.g. "RetroArch keeps saves in a folder RommDeck can't read".
    pub issues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SettingsModel {
    pub server_url: Option<String>,
    pub username: Option<String>,
    pub device_name: Option<String>,
    pub library_roots: Vec<LibraryRootInfo>,
    pub emulators: Vec<EmulatorInfo>,
    /// all | auto | off
    pub states_mode: String,
}

// ---------- Events ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
}

/// What a toast says, as a code with its values: the UI words it in the
/// user's language (design 05 §5.10). `rd_core::Notice`, plus the demo's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A session's save reached RomM.
    SaveUploaded,
    /// Pre-launch sync loaded a newer save from RomM.
    SaveDownloaded,
    /// A session's save stays here until RomM can be reached.
    SavedOffline,
    /// RomM refused this device's sign-in: reconnect in Settings.
    SignInRefused,
    /// A game's save folder cannot be read.
    SavesUnreadable { reason: String },
    DownloadFailed {
        game_name: String,
        failure: DownloadFailure,
    },
    /// "Download and play": downloaded, but no emulator plays the platform.
    DownloadedNeedsEmulator { platform_name: String },
    /// "Download and play": the game's files are not on this device.
    DownloadedFilesMissing,
    /// "Download and play" could not start the game.
    LaunchFailed { error: LaunchError },
    /// The save work at the end of a session failed.
    SessionSaveFailed { detail: String },
    /// RomM no longer lists this many games; they stay until confirmed.
    RemovalsHeld { count: u32 },
    /// The sign-in could not go into the OS keystore.
    KeystoreUnavailable,
    /// Demo mode: a conflict was answered.
    ConflictAnswered { choice: ConflictChoiceDto },
    /// Demo mode: "Sync now" finished; `games` synced.
    SyncFinished { games: u32 },
}

/// Normalised controller navigation (design 05 §5.6), delivered only to the Control surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Options,
    Search,
    TabPrev,
    TabNext,
    PanelLeft,
    PanelRight,
    Start,
    Select,
    SwapScreens,
    LetterPrev,
    LetterNext,
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    /// Library data changed; re-query what is on screen.
    LibraryChanged,
    StatusChanged {
        status: AppStatus,
    },
    /// Bytes received of a download, with its smoothed speed and the time
    /// left once they are known.
    DownloadProgress {
        game_id: i64,
        received: u64,
        total: u64,
        bytes_per_sec: Option<u64>,
        eta_secs: Option<u64>,
    },
    InstallChanged {
        game_id: i64,
    },
    /// A download finished: the game is installed (after its
    /// `InstallChanged`). The UI says so and plays `download_done`.
    DownloadFinished {
        game_id: i64,
        game_name: String,
    },
    SyncChanged {
        game_id: Option<i64>,
    },
    ConflictDetected {
        conflict: ConflictInfo,
    },
    SessionStarted {
        game_id: i64,
    },
    SessionEnded {
        game_id: i64,
    },
    Notice {
        level: NoticeLevel,
        notice: Notice,
    },
    Nav {
        action: NavAction,
    },
    /// The battery or network changed (`api::shell::device_status`).
    DeviceStatusChanged {
        status: super::shell::DeviceStatus,
    },
    /// Another controller is in use, or its family is now known
    /// (`api::shell::controller_status`).
    ControllerChanged {
        controller: super::shell::ControllerStatus,
    },
}
