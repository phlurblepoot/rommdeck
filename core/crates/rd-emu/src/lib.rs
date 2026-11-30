//! Emulator catalog, detection, player selection, launch planning, session
//! tracking and save profiles (design 04; save locations from design 03 §3.4–3.5).
//!
//! - [`catalog`]: the data under `data/catalog/`, embedded and validated, with an
//!   optional override directory.
//! - [`detect`]: finding installed players (desktop paths, `PATH`, Steam, Flatpak;
//!   Android packages through [`rd_platform::PackageQuery`]) and the
//!   `emulator_install` table.
//! - [`locations`]: an install's config, cores, BIOS and default save folders.
//! - [`player`]: player ids, choosing a player and the `player_preference` table.
//! - [`launch`]: building the [`rd_platform::LaunchSpec`] for a game.
//! - [`retroarch`]: `retroarch.cfg` parsing and RetroArch's save and state paths.
//! - [`save`]: save labels and a game's save files for a player.
//! - [`session`]: the `play_session` tracker, recovery and Android "maybe open" marks.
//!
//! Decision logic is pure and table-tested; I/O sits behind [`host::HostFs`],
//! [`rd_platform::PackageQuery`] and a `rusqlite::Connection`.

pub mod catalog;
pub mod detect;
pub mod host;
pub mod launch;
pub mod locations;
pub mod player;
pub mod retroarch;
pub mod save;
pub mod session;
pub mod template;

pub use catalog::{Catalog, CatalogError};
pub use detect::{DetectedInstall, EmulatorInstall, InstallLocation};
pub use launch::{DisplayRequest, GameFiles, LaunchPlan, PlanError, SessionOptions, plan_launch};
pub use locations::Locations;
pub use player::{PlayerRef, Preferences, SelectedPlayer, select_player};
pub use save::{GameSaveFiles, SaveContext, game_save_files, save_label};
pub use session::{SessionTracker, TrackerConfig};
