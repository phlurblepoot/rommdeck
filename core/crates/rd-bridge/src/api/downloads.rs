//! The Downloads page (design 05 §5.5): reordering the queue, installed
//! games grouped by library folder with their sizes and each folder's free
//! space, and "Free up space". The queue itself (`downloads`, pause,
//! resume, cancel) is in `api::app`; its order, speed and time left are
//! `rd_download::order`'s, and the space orders `rd_core::storage`'s. These
//! are thin wrappers and DTOs.

use anyhow::Result;

use super::app::backend;
use super::types::{DownloadItem, GameTile, LibraryRootInfo};
use crate::downloads_backend;

/// An installed game and the space it takes.
#[derive(Debug, Clone)]
pub struct InstalledGame {
    pub game: GameTile,
    /// Its library folder; None for a game found in place.
    pub root_id: Option<i64>,
    pub size_bytes: u64,
    /// ISO-8601 UTC.
    pub installed_at: Option<String>,
    /// Last played here or on another device, ISO-8601 UTC.
    pub last_played: Option<String>,
}

/// What kind of volume a library folder is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageVolume {
    /// Android's shared internal storage.
    Internal,
    /// A removable card.
    SdCard,
}

/// A library folder: its free space, what its games use, and the games
/// (largest first).
#[derive(Debug, Clone)]
pub struct StorageRoot {
    pub root: LibraryRootInfo,
    /// Internal storage or an SD card when the path says so (Android), for
    /// the UI to name; otherwise the UI shows the path.
    pub volume: Option<StorageVolume>,
    pub games: Vec<InstalledGame>,
}

/// Installed games by library folder.
#[derive(Debug, Clone)]
pub struct StorageOverview {
    /// In the order the folders were added.
    pub roots: Vec<StorageRoot>,
    /// Games found in place, outside the library folders (largest first).
    pub elsewhere: Vec<InstalledGame>,
}

#[derive(Debug, Clone)]
pub struct UninstallFailure {
    pub game_id: i64,
    pub game_name: String,
    pub message: String,
}

/// What "Free up space" did.
#[derive(Debug, Clone)]
pub struct UninstallReport {
    pub removed: Vec<i64>,
    /// The removed games' sizes, added up.
    pub freed_bytes: u64,
    /// Games left installed (a running game), with why.
    pub failed: Vec<UninstallFailure>,
}

/// Reorder the queue: move a waiting download (queued or paused) to
/// `position` among the waiting ones, 0 being the next to start. Running
/// downloads stay on top and are not interrupted; the order survives a
/// restart. Returns the queue afterwards.
pub async fn download_move(game_id: i64, position: u32) -> Result<Vec<DownloadItem>> {
    downloads_backend::download_move(&*backend()?, game_id, position as usize).await
}

/// Installed games by library folder, with sizes and free space.
pub async fn storage_overview() -> Result<StorageOverview> {
    downloads_backend::storage_overview(&*backend()?).await
}

/// "Free up space": every installed game, the one untouched longest first
/// (last played, or installed if later; then the bigger one).
pub async fn free_up_candidates() -> Result<Vec<InstalledGame>> {
    downloads_backend::free_up_candidates(&*backend()?).await
}

/// Uninstall several games. Saves stay with the emulator and in the vault.
/// A game that cannot go (it is running) is reported; the rest still go.
pub async fn uninstall_games(game_ids: Vec<i64>) -> Result<UninstallReport> {
    downloads_backend::uninstall_games(&*backend()?, &game_ids).await
}
