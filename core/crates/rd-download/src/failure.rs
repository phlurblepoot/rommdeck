//! Why a download failed, as a code the UI words in the user's language
//! (design 05 §5.10) with the technical detail (an OS or HTTP error, a file
//! name) that is shown as it is.
//!
//! The queue keeps the last failure of each game (`download.error`,
//! `install.error`) as [`Failure::encode`]'s JSON. Text stored by builds
//! before the codes reads back as [`Failure::Other`].

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Failure {
    /// The server cannot be reached (retried; being offline never gives up).
    Offline,
    /// The server answered with an error.
    Server { detail: String },
    /// The file is no longer on the server.
    NotOnServer,
    /// RomM did not accept the sign-in: reconnect, then retry.
    SignInRefused,
    /// The library folder's drive is full.
    DiskFull,
    /// Not enough free space for the game, checked before it starts.
    NotEnoughSpace { needed: u64, available: u64 },
    /// A file could not be written.
    WriteFailed { detail: String },
    /// A file did not verify. After the last attempt the server's checksum
    /// is probably out of date (rescan the game in RomM).
    Checksum { detail: String },
    /// An archive could not be extracted.
    ExtractFailed { detail: String },
    /// A file changed on the server: refresh the library, then retry.
    ChangedOnServer { file: String },
    /// The transfer was cut short.
    Interrupted { detail: String },
    /// Anything else, and text stored by builds before the codes.
    Other { detail: String },
}

impl Failure {
    /// The stored form.
    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| self.to_string())
    }

    /// A stored failure; anything that is not [`Failure::encode`]'s JSON is
    /// [`Failure::Other`] with the text as its detail.
    pub fn decode(stored: &str) -> Self {
        serde_json::from_str(stored).unwrap_or_else(|_| Failure::Other {
            detail: stored.to_owned(),
        })
    }

    /// The technical detail, if any.
    pub fn detail(&self) -> Option<&str> {
        match self {
            Failure::Server { detail }
            | Failure::WriteFailed { detail }
            | Failure::Checksum { detail }
            | Failure::ExtractFailed { detail }
            | Failure::Interrupted { detail }
            | Failure::Other { detail } => Some(detail),
            Failure::ChangedOnServer { file } => Some(file),
            Failure::Offline
            | Failure::NotOnServer
            | Failure::SignInRefused
            | Failure::DiskFull
            | Failure::NotEnoughSpace { .. } => None,
        }
    }
}

/// English, for logs and tests. The UI words the code itself.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Offline => f.write_str("the server cannot be reached"),
            Failure::Server { detail } => write!(f, "the server answered with an error: {detail}"),
            Failure::NotOnServer => f.write_str("this file is no longer on the server"),
            Failure::SignInRefused => {
                f.write_str("RomM did not accept the sign-in; reconnect, then retry")
            }
            Failure::DiskFull => f.write_str("the library folder's drive is full"),
            Failure::NotEnoughSpace { needed, available } => write!(
                f,
                "not enough free space: {needed} bytes needed, {available} available"
            ),
            Failure::WriteFailed { detail } => write!(f, "could not write a file: {detail}"),
            Failure::Checksum { detail } => write!(f, "a file failed verification: {detail}"),
            Failure::ExtractFailed { detail } => write!(f, "could not extract: {detail}"),
            Failure::ChangedOnServer { file } => write!(
                f,
                "{file} changed on the server; refresh the library and try again"
            ),
            Failure::Interrupted { detail } => write!(f, "the transfer was cut short: {detail}"),
            Failure::Other { detail } => f.write_str(detail),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_survive_the_queue_and_old_text_reads_as_other() {
        let table = [
            Failure::Offline,
            Failure::NotOnServer,
            Failure::NotEnoughSpace {
                needed: 10,
                available: 3,
            },
            Failure::ChangedOnServer {
                file: "Game.gb".into(),
            },
            Failure::Checksum {
                detail: "Game.gb did not match the server's sha1".into(),
            },
        ];
        for f in table {
            assert_eq!(Failure::decode(&f.encode()), f, "{f:?}");
        }
        assert_eq!(
            Failure::decode("the library folder's drive is full"),
            Failure::Other {
                detail: "the library folder's drive is full".into()
            },
            "text from an older build"
        );
        assert_eq!(
            Failure::decode(r#"{"kind":"something_new"}"#),
            Failure::Other {
                detail: r#"{"kind":"something_new"}"#.into()
            }
        );
    }

    #[test]
    fn only_some_failures_carry_a_detail() {
        // (failure, detail)
        let table = [
            (Failure::Offline, None),
            (Failure::DiskFull, None),
            (
                Failure::WriteFailed {
                    detail: "denied".into(),
                },
                Some("denied"),
            ),
            (
                Failure::ChangedOnServer {
                    file: "A.gb".into(),
                },
                Some("A.gb"),
            ),
        ];
        for (failure, detail) in table {
            assert_eq!(failure.detail(), detail, "{failure:?}");
        }
    }
}
