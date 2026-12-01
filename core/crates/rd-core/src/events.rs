//! The event bus (design 01 §1.4): the core pushes changes, and every
//! subscriber (one per Flutter surface, through the bridge) re-queries what
//! it shows.

use rd_model::GameId;
use tokio::sync::broadcast;

use crate::views::ConflictView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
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
        message: String,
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

    pub fn notice(&self, level: NoticeLevel, message: impl Into<String>) {
        self.emit(CoreEvent::Notice {
            level,
            message: message.into(),
        });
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
        bus.notice(NoticeLevel::Info, "hello");
        assert_eq!(rx.try_recv().unwrap(), CoreEvent::LibraryChanged);
        assert_eq!(
            rx.try_recv().unwrap(),
            CoreEvent::Notice {
                level: NoticeLevel::Info,
                message: "hello".into()
            }
        );
        // Emitting with nobody listening is fine.
        drop(rx);
        bus.emit(CoreEvent::StatusChanged);
    }
}
