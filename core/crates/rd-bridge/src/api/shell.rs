//! The shell (design 05 §5.1, §5.5): the status bar's battery and network,
//! the controller in use and the glyphs its button hints draw, which hints
//! show, and the Sync center behind the LT Activity panel.
//!
//! The rules live in `rd_input::glyphs`, `rd_input::controller`,
//! `rd_platform::device` and `rd_core::sync_center`; these are thin
//! wrappers and DTOs. Changes arrive as `AppEvent::DeviceStatusChanged`,
//! `AppEvent::ControllerChanged` and `AppEvent::StatusChanged` (whose
//! `AppStatus` carries the sync state).

use anyhow::Result;
use flutter_rust_bridge::frb;

use super::app::backend;
use super::theme::ButtonHintsPref;
use super::types::{ConflictChoiceDto, ConflictInfo, NavAction, SyncState};
use crate::shell_backend;

// ---------- Battery and network ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryInfo {
    /// 0–100.
    pub percent: u8,
    /// On external power (charging, or full while plugged in).
    pub charging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkKind {
    /// The OS does not say: the UI hides the icon.
    Unknown,
    /// Not connected.
    Disconnected,
    Wifi,
    Ethernet,
    Cellular,
    Other,
}

/// What the status bar shows on the right. `battery` is None when the
/// device has none or the OS does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceStatus {
    pub battery: Option<BatteryInfo>,
    pub network: NetworkKind,
}

/// The battery and network now (demo mode: a fixed sample). Changes arrive
/// as `AppEvent::DeviceStatusChanged`.
pub async fn device_status() -> Result<DeviceStatus> {
    Ok(shell_backend::device_status(&*backend()?))
}

// ---------- Controller and button hints ----------

/// Whose button labels the hints draw (05 §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerFamily {
    Xbox,
    PlayStation,
    Nintendo,
    /// A pad RommDeck does not recognise: glyphs show button positions.
    Generic,
}

/// The pad in use: the last one to press a button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerStatus {
    /// False when no pad is connected; `family` is then Xbox, the design's
    /// default naming.
    pub connected: bool,
    pub family: ControllerFamily,
    pub name: Option<String>,
}

/// The active controller now. Changes arrive as `AppEvent::ControllerChanged`.
#[frb(sync)]
pub fn controller_status() -> ControllerStatus {
    shell_backend::controller(rd_input::active_controller())
}

/// How a glyph is drawn; `ButtonGlyph::text` goes inside (and is what a
/// screen reader says).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphShape {
    /// A round face button with a letter.
    Letter,
    Cross,
    Circle,
    Square,
    Triangle,
    /// Four dots in a diamond, `position` filled.
    Position,
    Bumper,
    Trigger,
    /// Three short lines.
    Menu,
    /// Two overlapping rectangles.
    View,
    Plus,
    Minus,
    /// A small text pill.
    Pill,
    Stick,
    Dpad,
}

/// A face button's place on the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacePosition {
    Bottom,
    Right,
    Left,
    Top,
}

/// The glyph of the button that performs `action`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonGlyph {
    pub action: NavAction,
    pub shape: GlyphShape,
    pub text: String,
    pub position: Option<FacePosition>,
}

/// The glyph of every action for a controller family, with the Nintendo
/// layout (A/B and X/Y swapped) on or off. Directions share the D-pad glyph.
#[frb(sync)]
pub fn button_glyphs(family: ControllerFamily, nintendo_layout: bool) -> Vec<ButtonGlyph> {
    shell_backend::glyphs(family, nintendo_layout)
}

/// The hints to show, of those a page offers, in its order: all of them
/// (`Always`), only the non-obvious ones (`Contextual`: not Confirm, Back,
/// moving or switching tabs), or none (`Off`).
#[frb(sync)]
pub fn visible_hints(mode: ButtonHintsPref, offered: Vec<NavAction>) -> Vec<NavAction> {
    shell_backend::visible_hints(mode, &offered)
}

// ---------- Sync center ----------

/// Why a game's saves wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncWaitReason {
    /// A save made here is not on the server yet.
    Upload,
    /// The server did not answer.
    Offline,
    /// A transfer failed; it is retried.
    Retry,
    /// The server refused the sign-in: reconnect in Settings.
    Reconnect,
    /// RommDeck cannot read the save's folder.
    Unreadable,
}

#[derive(Debug, Clone)]
pub struct SyncWaitingItem {
    pub game_id: i64,
    pub game_name: String,
    pub reason: SyncWaitReason,
    pub detail: Option<String>,
    /// ISO-8601 UTC.
    pub since: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SyncRecentItem {
    pub game_id: i64,
    pub game_name: String,
    /// ISO-8601 UTC.
    pub at: String,
}

/// The Sync center (05 §5.5): everything waiting to sync, open conflicts,
/// the last sync per game, and whether "Sync now" can run.
#[derive(Debug, Clone)]
pub struct SyncOverview {
    pub state: SyncState,
    pub online: bool,
    pub syncing: bool,
    /// Oldest first.
    pub waiting: Vec<SyncWaitingItem>,
    /// Oldest first.
    pub conflicts: Vec<ConflictInfo>,
    /// Newest first.
    pub recent: Vec<SyncRecentItem>,
    /// ISO-8601 UTC.
    pub last_sync: Option<String>,
    pub can_sync_now: bool,
}

pub async fn sync_overview() -> Result<SyncOverview> {
    shell_backend::sync_overview(&*backend()?).await
}

/// "Sync now": reconcile every game with work and every installed game,
/// then upload play sessions. Returns the Sync center afterwards.
pub async fn sync_now() -> Result<SyncOverview> {
    let b = backend()?;
    shell_backend::sync_now(&b).await?;
    shell_backend::sync_overview(&b).await
}

/// Answer a stored conflict from the Sync center, without launching the
/// game (unlike `resolve_conflict`, which answers a launch's prompt).
/// `PlayWithoutSync` is not an answer here.
pub async fn resolve_sync_conflict(conflict_id: i64, choice: ConflictChoiceDto) -> Result<()> {
    shell_backend::resolve(&*backend()?, conflict_id, choice).await
}
