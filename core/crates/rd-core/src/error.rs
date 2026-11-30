//! The error every `rd-core` command returns. The bridge maps it to
//! `{code, message}` for the UI (design 01 §1.4); [`CoreError::code`] is the
//! stable message key.

use rd_db::rusqlite;

/// Shorthand for `Result<T, CoreError>`.
pub type Result<T, E = CoreError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// No RomM server is paired (or the user signed out).
    #[error("RommDeck is not signed in to a RomM server")]
    NotPaired,
    /// `pair_poll` without a `pair_start`.
    #[error("no pairing is in progress")]
    NoPairing,
    #[error("{0}")]
    Romm(#[from] rd_romm::RommError),
    #[error("{0}")]
    Sync(#[from] rd_sync::SyncError),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    DbOpen(#[from] rd_db::DbError),
    #[error("play session error: {0}")]
    Session(#[from] rd_emu::session::SessionError),
    #[error("emulator catalog error: {0}")]
    Catalog(String),
    /// An OS service (keystore, launcher, package manager) failed.
    #[error("{0}")]
    Platform(String),
    /// WIRE-LIBRARY: the library, download and media crates are being built
    /// in parallel; their commands return this until they are wired in.
    #[error("the game library is not wired into this build yet")]
    LibraryNotWired,
    #[error("unknown game {0}")]
    UnknownGame(i64),
    #[error("{0}")]
    Invalid(String),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl CoreError {
    /// A stable key for the UI's localised message.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotPaired => "not_paired",
            Self::NoPairing => "no_pairing",
            Self::Romm(e) if e.is_offline() => "offline",
            Self::Romm(e) if e.is_unauthorized() => "unauthorized",
            Self::Romm(rd_romm::RommError::UnsupportedVersion { .. }) => "unsupported_server",
            Self::Romm(rd_romm::RommError::NotRomm) => "not_romm",
            Self::Romm(rd_romm::RommError::Tls { .. }) => "tls",
            Self::Romm(_) => "server",
            Self::Sync(_) => "sync",
            Self::Db(_) | Self::DbOpen(_) => "database",
            Self::Session(_) => "session",
            Self::Catalog(_) => "catalog",
            Self::Platform(_) => "platform",
            Self::LibraryNotWired => "library_not_wired",
            Self::UnknownGame(_) => "unknown_game",
            Self::Invalid(_) => "invalid",
            Self::Io(_) => "io",
            Self::Internal(_) => "internal",
        }
    }

    pub(crate) fn platform(e: anyhow::Error) -> Self {
        Self::Platform(format!("{e:#}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(CoreError::NotPaired.code(), "not_paired");
        assert_eq!(
            CoreError::Romm(rd_romm::RommError::Timeout).code(),
            "offline"
        );
        assert_eq!(
            CoreError::Romm(rd_romm::RommError::Unauthorized).code(),
            "unauthorized"
        );
        assert_eq!(CoreError::LibraryNotWired.code(), "library_not_wired");
    }
}
