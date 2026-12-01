//! The game page (design 05 §5.4): the Info tab's facts and the header's
//! play times, the Saves tab's history with restore, pin and export (design
//! 03 §3.6), and the Activity tab's sessions and weekly graph.
//!
//! The rules live in `rd_sync::history` (retention, restore, pin, export
//! names) and `rd_core::game_page` (the views and the weekly buckets);
//! these are thin wrappers and DTOs. The header, tile and summary still come
//! from `game_detail` (`api::app`).

use anyhow::Result;

use super::app::backend;
use super::types::{ConflictInfo, SyncBadge};
use crate::game_backend;

// ---------- Info ----------

/// Another version of the same game on RomM (a region, a revision).
#[derive(Debug, Clone)]
pub struct GameSibling {
    pub id: i64,
    pub name: String,
}

/// What the Info tab lists, and the header's play times.
#[derive(Debug, Clone)]
pub struct GameFacts {
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// The metadata's companies, for games whose developer and publisher
    /// are not told apart.
    pub companies: Vec<String>,
    pub genres: Vec<String>,
    pub franchises: Vec<String>,
    /// `YYYY-MM-DD`.
    pub release_date: Option<String>,
    pub regions: Vec<String>,
    pub languages: Vec<String>,
    pub player_count: Option<String>,
    /// 0–100.
    pub rating: Option<f64>,
    /// The file or folder name on the server.
    pub file_name: String,
    pub size_bytes: u64,
    pub file_count: u32,
    /// A trailer on YouTube, when RomM's metadata has one.
    pub youtube_video_id: Option<String>,
    /// Finished sessions on this device.
    pub playtime_here_minutes: u32,
    /// RomM's total across every device (RomM keeps no total: the sum of
    /// the game's play sessions on the server, plus any not sent yet).
    /// None until the server has answered.
    pub playtime_total_minutes: Option<u32>,
    pub siblings: Vec<GameSibling>,
}

/// The Info tab's facts and the header's play times. Read after
/// `game_detail`, which asks the server for the detail and play sessions.
pub async fn game_facts(game_id: i64) -> Result<GameFacts> {
    game_backend::facts(&*backend()?, game_id)
}

// ---------- Saves ----------

/// Where a version came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOrigin {
    /// Saved by a game session on this device.
    PlayedHere,
    /// Downloaded from RomM.
    Downloaded,
    /// Found on disk, changed outside RommDeck (adopted, or backed up
    /// before an overwrite).
    FoundOnDisk,
    /// Restored from the save history.
    Restored,
    Imported,
}

/// Why the vault keeps a version (03 §3.6), the first reason that applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveKeep {
    /// The current save.
    Current,
    Pinned,
    /// Not on RomM yet.
    Unsynced,
    /// Part of an open conflict.
    Conflict,
    /// Among the newest of its slot.
    Recent,
    /// Older than the newest kept: the next sync may remove it unless it
    /// is pinned.
    MayBeRemoved,
}

/// Whether a version can be restored now, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveRestoreCheck {
    /// It can. `other_slot`: it comes from another playthrough and is copied
    /// into the one being played.
    Available { other_slot: bool },
    /// It is the current save.
    AlreadyCurrent,
    /// The game is running.
    Running,
    /// The game's emulator has no save support RommDeck knows.
    NoSaveFolder,
    /// The save folder cannot be read.
    Unreadable { reason: String },
    /// Another emulator (or file type) made it.
    OtherEmulator {
        version_emulator: String,
        current_emulator: String,
    },
    /// A conflict on the slot waits for an answer.
    ConflictOpen,
}

/// One version in a slot's history.
#[derive(Debug, Clone)]
pub struct SaveEntry {
    pub id: i64,
    /// ISO-8601 UTC. Shown only; never used to decide.
    pub created_at: String,
    /// The device that made it (None: downloaded from RomM).
    pub device: Option<String>,
    pub this_device: bool,
    pub origin: SaveOrigin,
    pub size: u64,
    pub is_head: bool,
    pub pinned: bool,
    /// Confirmed on RomM.
    pub on_server: bool,
    /// Made here and not on RomM yet.
    pub waiting: bool,
    /// Play time of the session that saved it.
    pub play_minutes: Option<u32>,
    pub keep: SaveKeep,
    pub restore: SaveRestoreCheck,
}

/// One save slot (a playthrough) and its versions, newest first.
#[derive(Debug, Clone)]
pub struct SaveSlot {
    /// `autosave`, or a playthrough's name.
    pub slot: String,
    /// The emulator label (libretro core id or emulator id).
    pub emulator: String,
    pub ext: String,
    /// The slot the game plays now (restores go here).
    pub current: bool,
    pub status: SyncBadge,
    /// ISO-8601 UTC: when it last agreed with RomM.
    pub last_synced: Option<String>,
    pub versions: Vec<SaveEntry>,
}

/// Whether RommDeck can reach the game's save folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveFolderState {
    Ok,
    /// The game's emulator has no save support RommDeck knows.
    NoSaveSupport,
    Unreadable {
        reason: String,
    },
}

/// The Saves tab.
#[derive(Debug, Clone)]
pub struct SaveHistory {
    /// The slot being played first.
    pub slots: Vec<SaveSlot>,
    pub conflicts: Vec<ConflictInfo>,
    /// Versions kept per slot besides current, pinned and unsynced ones.
    pub retention: u32,
    pub folder: SaveFolderState,
}

/// What a restore did.
#[derive(Debug, Clone)]
pub enum RestoreSaveResult {
    /// That version already was the current save.
    AlreadyCurrent,
    /// Not restored; nothing changed.
    NotRestored { why: SaveRestoreCheck },
    /// Restored, and RomM has it: other devices follow.
    Synced,
    /// Restored here; it uploads when RomM can be reached.
    Waiting,
    /// Restored here, but another device changed the save meanwhile: ask
    /// which to keep (`resolve_sync_conflict`).
    Conflict { conflict: ConflictInfo },
}

/// What pinning did.
#[derive(Debug, Clone, Copy)]
pub struct PinSaveResult {
    pub changed: bool,
    /// RomM 5.5: whether the server pinned the snapshot too. None when there
    /// is nothing to pin on the server (RomM 5.4, or not uploaded yet).
    pub server_pinned: Option<bool>,
}

/// Every slot's history with what retention keeps and what can be
/// restored, the game's open conflicts, and whether its save folder can be
/// reached.
pub async fn save_history(game_id: i64) -> Result<SaveHistory> {
    game_backend::save_history(&*backend()?, game_id)
}

/// Restore a version: it becomes the current save (written through the
/// backup-first writer, as a new version), and syncs as a change made here.
/// The save it replaces stays in the history. Nothing is ever deleted.
pub async fn restore_save(version_id: i64) -> Result<RestoreSaveResult> {
    game_backend::restore(&*backend()?, version_id).await
}

/// Pin (kept whatever the retention) or unpin a version.
pub async fn pin_save(version_id: i64, pinned: bool) -> Result<PinSaveResult> {
    game_backend::pin(&*backend()?, version_id, pinned).await
}

/// Copy a version into `dest_dir` (created when missing) as
/// `<game> - <slot> - <time> UTC.<ext>` (a multi-file save as its zip),
/// never replacing a file. Returns the file's path. On Android the UI
/// passes `android_export_folder`'s answer, as for diagnostics.
pub async fn export_save(version_id: i64, dest_dir: String) -> Result<String> {
    game_backend::export(&*backend()?, version_id, &dest_dir).await
}

// ---------- Activity ----------

/// A finished play session on this device.
#[derive(Debug, Clone)]
pub struct PlaySessionInfo {
    pub id: i64,
    /// ISO-8601 UTC.
    pub started_at: String,
    pub ended_at: String,
    /// Active play time.
    pub minutes: u32,
    /// The emulator it ran in, as shown ("RetroArch · snes9x").
    pub player: String,
    /// Sent to RomM.
    pub uploaded: bool,
}

/// One bar of the weekly graph.
#[derive(Debug, Clone)]
pub struct WeekPlaytime {
    /// The week's Monday, `YYYY-MM-DD`, in the user's time zone.
    pub week_start: String,
    pub minutes: u32,
}

/// The Activity tab.
#[derive(Debug, Clone)]
pub struct GameActivity {
    /// Newest first (the latest 50).
    pub sessions: Vec<PlaySessionInfo>,
    pub session_count: u32,
    pub minutes_here: u32,
    /// RomM's total across every device, when the server has answered.
    pub minutes_all_devices: Option<u32>,
    /// Oldest first; the last is this week.
    pub weeks: Vec<WeekPlaytime>,
    pub first_played: Option<String>,
    pub last_played: Option<String>,
    pub longest_minutes: u32,
}

/// This device's play sessions of a game, its totals, and the minutes
/// played in each of the last `weeks` weeks (Monday-start, in the user's
/// time zone: `utc_offset_minutes` is what the OS says now).
pub async fn game_activity(
    game_id: i64,
    utc_offset_minutes: i32,
    weeks: u32,
) -> Result<GameActivity> {
    game_backend::activity(&*backend()?, game_id, utc_offset_minutes, weeks)
}
