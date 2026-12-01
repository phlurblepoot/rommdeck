//! Read models the core hands to the bridge: shaped for screens, not tables
//! (design 01 §1.4). The bridge copies them into its Dart-facing DTOs.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
pub use rd_download::DownloadStatus;
pub use rd_library::query::{GameQuery, GameRow, PlatformRow, Sort as LibrarySort};
pub use rd_library::{SyncProgress, SyncReport};
use rd_model::{ConflictContext, GameId, SaveSource, SaveVersionId};

/// What the shell needs to know at a glance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreStatus {
    pub paired: bool,
    /// The server address (shown in Settings only).
    pub server_url: Option<String>,
    pub username: Option<String>,
    pub server_version: Option<String>,
    /// The server answered the last time RommDeck asked.
    pub online: bool,
    /// The first library sync has finished at least once.
    pub library_ready: bool,
    /// The status bar's sync indicator (design 05 §5.1).
    pub sync: crate::sync_center::SyncState,
    /// Games whose saves wait to upload or to retry.
    pub sync_waiting: u32,
    /// Games with an open save conflict.
    pub sync_conflicts: u32,
}

/// The answer to "is this a RomM server RommDeck can use?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCheck {
    /// The address that answered (with the scheme that worked).
    pub url: String,
    pub version: String,
    /// RomM 5.4 or newer.
    pub supported: bool,
    /// RomM 5.5 channels and snapshots.
    pub save_sync_v2: bool,
    /// Why it cannot be used, when `supported` is false.
    pub message: Option<String>,
}

/// A started device pairing: show the code and a QR of the URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingCode {
    pub user_code: String,
    pub verification_url: String,
    pub expires_in_secs: u32,
    pub interval_secs: u32,
}

/// One poll of the device pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairPoll {
    Pending,
    Approved {
        username: String,
    },
    Denied,
    Expired,
    Failed {
        message: String,
    },
    /// The pairing was cancelled while this poll ran; its answer was dropped.
    Cancelled,
}

/// One side of a save conflict.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConflictSide {
    pub device: Option<String>,
    pub time: Option<DateTime<Utc>>,
    pub playtime_minutes: Option<u32>,
    pub screenshot_path: Option<PathBuf>,
}

/// A stored save conflict, as the prompt shows it (design 03 §3.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictView {
    pub id: i64,
    pub game_id: GameId,
    pub game_name: String,
    pub slot: String,
    /// The lineage's emulator label.
    pub emulator: String,
    pub local: ConflictSide,
    pub server: ConflictSide,
    pub context: ConflictContext,
}

/// The answer of the one launch function (design 04 §4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayResult {
    /// The emulator started; the session id is the `play_session` row.
    Launched {
        session_id: i64,
    },
    /// Not installed: offer "Download and play".
    NeedsDownload,
    /// No emulator installed for the platform.
    NeedsEmulator {
        platform_name: String,
    },
    /// A save conflict must be answered first (it is stored with this id).
    Conflict {
        conflict: Box<ConflictView>,
    },
    Error {
        error: LaunchError,
    },
}

/// Why a game did not start, as a code the UI words (design 05 §5.10).
/// Details are technical text (OS and emulator errors) shown as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// The game is running already.
    AlreadyRunning,
    /// An earlier build installed it in RommDeck's private storage, which
    /// emulators cannot read: uninstall it, then download it again.
    PrivateInstall,
    /// The emulator is installed in a form that cannot be launched on this
    /// OS.
    WrongInstall { emulator: String },
    /// The emulator cannot open archives: the file must be extracted.
    NeedsExtraction { player: String },
    /// A multi-disc game needs an `.m3u` playlist, and has none.
    NeedsPlaylist { player: String },
    /// Any other problem with the emulator's set-up.
    Setup { detail: String },
    /// The launch could not be prepared or recorded.
    Prepare { detail: String },
    /// The emulator did not start.
    StartFailed { detail: String },
    /// Answering the save conflict failed, so the game did not start.
    ConflictNotResolved { detail: String },
}

impl LaunchError {
    /// The emulator's planning error, as a code.
    pub fn from_plan(e: rd_emu::PlanError) -> Self {
        use rd_emu::PlanError;
        match e {
            PlanError::WrongInstall { emulator, .. } => Self::WrongInstall { emulator },
            PlanError::NeedsExtraction { player, .. } => Self::NeedsExtraction { player },
            PlanError::NeedsM3u(player) => Self::NeedsPlaylist { player },
            other @ (PlanError::Player(_) | PlanError::Unresolved { .. }) => Self::Setup {
                detail: other.to_string(),
            },
        }
    }
}

impl std::fmt::Display for LaunchError {
    /// English, for logs and tests. The UI words the code itself.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning => f.write_str("this game is already running"),
            Self::PrivateInstall => {
                f.write_str("the game is installed where emulators cannot read it")
            }
            Self::WrongInstall { emulator } => {
                write!(f, "{emulator} cannot be launched on this OS as installed")
            }
            Self::NeedsExtraction { player } => write!(f, "{player} cannot open archives"),
            Self::NeedsPlaylist { player } => {
                write!(f, "{player} needs an .m3u playlist for multi-disc games")
            }
            Self::Setup { detail } => write!(f, "the emulator is not set up: {detail}"),
            Self::Prepare { detail } => write!(f, "could not prepare the launch: {detail}"),
            Self::StartFailed { detail } => write!(f, "the emulator did not start: {detail}"),
            Self::ConflictNotResolved { detail } => {
                write!(f, "the save conflict was not resolved: {detail}")
            }
        }
    }
}

/// The user's answer to a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictAnswer {
    KeepMine,
    UseTheirs,
    KeepBoth,
    /// Pre-launch only: launch on the local save, leave the conflict open.
    PlayWithoutSync,
}

impl From<ConflictAnswer> for rd_sync::Resolution {
    fn from(a: ConflictAnswer) -> Self {
        match a {
            ConflictAnswer::KeepMine => Self::KeepMine,
            ConflictAnswer::UseTheirs => Self::UseTheirs,
            ConflictAnswer::KeepBoth => Self::KeepBoth,
            ConflictAnswer::PlayWithoutSync => Self::PlayWithoutSync,
        }
    }
}

/// The sync badge of a game or save line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncBadge {
    None,
    Synced,
    Pending,
    Conflict,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveVersionView {
    pub id: SaveVersionId,
    pub created_at: DateTime<Utc>,
    /// "This device", or the device that produced it.
    pub device: Option<String>,
    pub source: SaveSource,
    pub size: u64,
    pub is_head: bool,
    pub pinned: bool,
    pub on_server: bool,
}

/// One save line of a game with its local history (design 03 §3.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveLineView {
    pub slot: String,
    pub emulator: String,
    pub ext: String,
    pub status: SyncBadge,
    pub last_synced: Option<DateTime<Utc>>,
    pub versions: Vec<SaveVersionView>,
}

/// The player a game would launch with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerView {
    /// `retroarch:snes9x`.
    pub player_id: String,
    pub name: String,
    pub installed: bool,
}

/// An emulator of the catalog on this OS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorView {
    pub id: String,
    pub name: String,
    pub installed: bool,
    /// Executable path, `flatpak:<id>` or Android package.
    pub location: Option<String>,
    /// Set by the user ("Browse…") rather than detected.
    pub user_added: bool,
    /// Names of the platforms it plays.
    pub platforms: Vec<String>,
    /// Setup problems, e.g. "RetroArch's save folder is unknown".
    pub issues: Vec<String>,
}

/// The Settings screen (library folders: [`crate::Core::library_roots`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsView {
    pub server_url: Option<String>,
    pub username: Option<String>,
    pub device_name: String,
    pub emulators: Vec<EmulatorView>,
    /// `all | auto | off` (states sync is Milestone 4; always `off` now).
    pub states_mode: String,
}

/// A game as tiles and lists show it.
#[derive(Debug, Clone, PartialEq)]
pub struct GameTileView {
    pub game: GameRow,
    /// The cached cover thumbnail (fetched in the background when missing).
    pub cover_path: Option<PathBuf>,
    /// Placeholder and accent colour (ARGB): the cover's dominant colour,
    /// else one derived from the name.
    pub color: u32,
    pub sync: SyncBadge,
    /// Why the last download failed, when it did.
    pub install_error: Option<rd_download::Failure>,
}

/// A platform folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformView {
    pub platform: PlatformRow,
    /// The cached logo (fetched in the background when missing).
    pub logo_path: Option<PathBuf>,
    /// Folder colour (ARGB).
    pub color: u32,
}

/// A game page.
#[derive(Debug, Clone, PartialEq)]
pub struct GameDetailView {
    pub tile: GameTileView,
    pub summary: Option<String>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    pub companies: Vec<String>,
    pub regions: Vec<String>,
    pub size_bytes: u64,
    /// Game content files (DLC, manuals and the like left out).
    pub file_count: u32,
    pub hero_path: Option<PathBuf>,
    pub screenshot_paths: Vec<PathBuf>,
    /// Across all devices when the server answered, else on this one.
    pub playtime_minutes: u32,
    pub player: Option<PlayerView>,
    pub saves: Vec<SaveLineView>,
}

/// A game in the download queue.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadView {
    pub tile: GameTileView,
    pub status: DownloadStatus,
}

/// A library folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootView {
    pub id: i64,
    pub path: String,
    pub free_bytes: u64,
    /// Installed games in it.
    pub used_by_games: u64,
}
