//! Save and state sync: vault, ledger, hashing, decision function, RomM 5.4 and
//! 5.5 strategies, play sessions. The spec is `docs/design/03-save-sync.md`.
//!
//! The crate does no HTTP and knows no emulator: it talks to RomM through the
//! [`server::SaveServer`] trait and finds saves through the
//! [`locator::SaveLocator`] trait. [`fake::FakeSaveServer`] simulates RomM 5.4
//! (and the parts of 5.5 the engine uses) in memory for tests.
//!
//! Module map, following the rules of §3.2:
//! * [`hash`]: the one hasher (RomM-compatible content hash, SHA-1, hash cache).
//! * [`unit`]: save units (file, files, folder) and their deterministic zip.
//! * [`vault`]: content-addressed blobs and the `save_version` table.
//! * [`writer`]: the one writer (backup first, atomic replace, verify, roll back).
//! * [`ledger`]: `sync_ledger`, moved only on confirmed transfers.
//! * [`decision`]: the pure §3.10 decision and the 5.4 cross-check.
//! * [`engine`]: per-game lock, pre-launch, session end, reconcile, conflicts.
//! * [`play`]: play-session recording and upload.
//! * [`history`]: the save history's retention, restore, pin and export
//!   decisions.

pub mod clock;
pub mod conflict;
pub mod decision;
pub mod engine;
pub mod error;
pub mod fake;
pub mod hash;
pub mod history;
pub mod ledger;
pub mod locator;
pub mod pending;
pub mod play;
pub mod server;
pub mod unit;
pub mod vault;
pub mod writer;

pub use engine::{
    Budget, ConflictPrompt, DiskOutcome, GameReport, HistoryEntry, HistoryView, PinOutcome,
    PreLaunch, Resolution, RestoreOutcome, SessionEnd, StatesMode, SyncConfig, SyncEngine,
    SyncStatus, Transfer, UnknownDiskPolicy,
};
pub use error::{Result, SyncError};
pub use locator::{Located, SaveLocator, SaveTarget};
pub use server::{SaveServer, ServerCapabilities, ServerError};
