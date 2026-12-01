//! Local mirror of the RomM catalog: first sync, delta refresh, removals,
//! per-user data, installs, search (design 02 §2.4–2.5, §2.8–2.9).
//!
//! - [`LibraryService`] talks to RomM and writes the mirror: the first sync,
//!   delta refreshes with the removal safety rules, per-user data, firmware,
//!   the game-detail cache and favourites with offline intents.
//! - [`query`] is the UI's read model: plain SQL over the mirror, no network.
//! - [`roots`] and [`install`] manage library folders and install records.
//!   The download queue itself lives in `rd-download`.
//!
//! Everything is keyed by the local `server.id`, whose row must exist before
//! the service writes anything (foreign keys are on).
//!
//! Timestamps are stored as RFC 3339 UTC with microseconds (`…T17:43:41.000000Z`),
//! so they sort as text.

pub mod install;
mod intents;
pub mod mirror;
mod natural;
pub mod query;
pub mod roots;
pub mod search;
mod service;

pub use natural::natural_cmp;
pub use rusqlite;
pub use service::LibraryService;

use chrono::{DateTime, SecondsFormat, Utc};

/// The shared database connection.
pub type Db = std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>;

/// Progress of a sync, for the Home progress card.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncProgress {
    /// Items done in the current phase (games on a full sync).
    pub done: u32,
    /// Items expected in the current phase (0 when unknown).
    pub total: u32,
    /// What is being synced: a platform name or a phase ("Collections").
    pub label: String,
}

/// What a sync changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncReport {
    /// Platforms with games written by this run: every one on a full sync,
    /// the new or changed ones on a refresh.
    pub platforms: u32,
    /// Games new to the mirror (or back after a removal).
    pub games_added: u32,
    /// Games whose server `updated_at` changed.
    pub games_updated: u32,
    /// Games marked removed (`removed_at`) because the server no longer lists them.
    pub games_removed: u32,
    /// True for a full sync.
    pub full: bool,
    /// Games that look removed but were *not* marked, because more than 20%
    /// of the library would vanish at once. Ask the user, then call
    /// [`LibraryService::confirm_removals`].
    pub removals_held: u32,
    /// True when an identifiers call failed, so no removals were applied.
    pub removals_skipped: bool,
}

/// Format a timestamp the way the mirror stores it.
pub(crate) fn ts(dt: &DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// Now, formatted for the mirror.
pub(crate) fn now() -> String {
    ts(&Utc::now())
}

/// Parse a stored timestamp.
pub(crate) fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    rd_romm::time::parse_datetime(s)
}

#[cfg(test)]
mod tests;
