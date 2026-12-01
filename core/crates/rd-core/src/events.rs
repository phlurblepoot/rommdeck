//! The event bus (design 01 §1.4): the core pushes changes, and every
//! subscriber (one per Flutter surface, through the bridge) re-queries what
//! it shows.

use rd_model::GameId;
use tokio::sync::broadcast;

use crate::views::{ConflictView, LaunchError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
}

/// What a notice says, as a code with its values: the UI words it in the
/// user's language (design 05 §5.10). Details are technical text (OS and
/// server errors) shown as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A session's save reached RomM.
    SaveUploaded,
    /// Pre-launch sync loaded a newer save from RomM.
    SaveDownloaded,
    /// A session's save stays on this device until RomM can be reached.
    SavedOffline,
    /// RomM refused this device's sign-in: reconnect in Settings.
    SignInRefused,
    /// A game's save folder cannot be read.
    SavesUnreadable { reason: String },
    /// A download gave up.
    DownloadFailed {
        game_name: String,
        failure: rd_download::Failure,
    },
    /// "Download and play": downloaded, but no emulator plays the platform.
    DownloadedNeedsEmulator { platform_name: String },
    /// "Download and play": the game's files are not on this device.
    DownloadedFilesMissing,
    /// "Download and play" could not start the game.
    LaunchFailed { error: LaunchError },
    /// The save work at the end of a session failed.
    SessionSaveFailed { detail: String },
    /// RomM no longer lists this many games; they are kept until the user
    /// confirms (02 §2.4).
    RemovalsHeld { count: u32 },
    /// The sign-in could not be stored in the OS keystore: pairing is
    /// needed again after a restart.
    KeystoreUnavailable,
}

/// Something changed in the core.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreEvent {
    /// Library data changed; re-query what is on screen.
    LibraryChanged,
    /// Pairing, connectivity or the server changed; re-read the status.
    StatusChanged,
    /// Bytes received of a download, with its smoothed speed and the time
    /// left once they are known.
    DownloadProgress {
        game: GameId,
        received: u64,
        total: u64,
        bytes_per_sec: Option<u64>,
        eta_secs: Option<u64>,
    },
    InstallChanged {
        game: GameId,
    },
    /// A download finished and the game is installed (after its
    /// `InstallChanged`). The UI says so and plays `download_done`.
    DownloadFinished {
        game: GameId,
    },
    /// A game's sync state changed (`None`: several games).
    SyncChanged {
        game: Option<GameId>,
    },
    /// A conflict was stored and waits for the user.
    ConflictDetected {
        conflict: Box<ConflictView>,
    },
    SessionStarted {
        game: GameId,
    },
    SessionEnded {
        game: GameId,
    },
    Notice {
        level: NoticeLevel,
        notice: Notice,
    },
}

/// Fan-out of [`CoreEvent`]s. Slow subscribers miss old events (they only
/// trigger re-queries, so the newest state is never lost).
#[derive(Debug, Clone)]
pub struct EventBus {
    tx: broadcast::Sender<CoreEvent>,
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self { tx }
    }

    pub fn emit(&self, event: CoreEvent) {
        tracing::debug!(?event, "core event");
        // No subscriber is not an error.
        let _ = self.tx.send(event);
    }

    pub fn notice(&self, level: NoticeLevel, notice: Notice) {
        self.emit(CoreEvent::Notice { level, notice });
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.tx.subscribe()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscribers_receive_events_in_order() {
        let bus = EventBus::new();
        let mut rx = bus.subscribe();
        bus.emit(CoreEvent::LibraryChanged);
        bus.notice(NoticeLevel::Success, Notice::SaveUploaded);
        assert_eq!(rx.try_recv().unwrap(), CoreEvent::LibraryChanged);
        assert_eq!(
            rx.try_recv().unwrap(),
            CoreEvent::Notice {
                level: NoticeLevel::Success,
                notice: Notice::SaveUploaded,
            }
        );
        // Emitting with nobody listening is fine.
        drop(rx);
        bus.emit(CoreEvent::StatusChanged);
    }
}
