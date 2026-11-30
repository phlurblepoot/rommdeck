use rd_db::rusqlite;

use crate::server::ServerError;

/// Errors of the sync engine.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("server error: {0}")]
    Server(#[from] ServerError),
    /// The save location exists but cannot be read (design 03 §3.2 rule 4).
    #[error("the save location cannot be read: {0}")]
    Unreadable(String),
    #[error("hash mismatch: expected {expected}, got {actual}")]
    HashMismatch { expected: String, actual: String },
    /// Writing to the save location failed. `rolled_back` says whether the
    /// original bytes were put back; they are in the vault either way.
    #[error("writing the save failed ({reason}); original bytes restored: {rolled_back}")]
    WriteFailed { reason: String, rolled_back: bool },
    #[error("the vault is missing blob {0}")]
    MissingBlob(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T, E = SyncError> = std::result::Result<T, E>;
