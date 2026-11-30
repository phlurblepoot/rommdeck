//! Plain domain types shared by every RommDeck crate: ids, enums and value objects.
//!
//! Nothing here does I/O. Crates that talk to RomM convert its API types into
//! these, and the database stores these.

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub i64);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(
    /// Local id of a paired RomM server (row id in `server`).
    ServerId
);
id_type!(
    /// RomM platform id.
    PlatformId
);
id_type!(
    /// RomM ROM id: one game in the library.
    GameId
);
id_type!(
    /// RomM ROM-file id: one file of a game.
    FileId
);
id_type!(
    /// RomM collection id (regular or smart).
    CollectionId
);
id_type!(
    /// Local row id of a library root folder.
    RootId
);
id_type!(
    /// Local row id of a save version in the vault.
    SaveVersionId
);

/// The device id RomM assigned to this install during pairing (a UUID string).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeviceId(pub String);

/// Install state of a game on this device (design 02 §2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallState {
    NotInstalled,
    Queued,
    Downloading,
    Paused,
    Verifying,
    Extracting,
    Installed,
    Failed,
    /// Installed earlier, but files are gone from disk.
    Missing,
    /// Installed, but the game was removed from the server.
    Orphaned,
}

impl InstallState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotInstalled => "not_installed",
            Self::Queued => "queued",
            Self::Downloading => "downloading",
            Self::Paused => "paused",
            Self::Verifying => "verifying",
            Self::Extracting => "extracting",
            Self::Installed => "installed",
            Self::Failed => "failed",
            Self::Missing => "missing",
            Self::Orphaned => "orphaned",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "not_installed" => Self::NotInstalled,
            "queued" => Self::Queued,
            "downloading" => Self::Downloading,
            "paused" => Self::Paused,
            "verifying" => Self::Verifying,
            "extracting" => Self::Extracting,
            "installed" => Self::Installed,
            "failed" => Self::Failed,
            "missing" => Self::Missing,
            "orphaned" => Self::Orphaned,
            _ => return None,
        })
    }
}

/// Category of a RomM ROM file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    Game,
    Dlc,
    Hack,
    Manual,
    Walkthrough,
    Patch,
    Update,
    Mod,
    Demo,
    Translation,
    Prototype,
    Cheat,
    Soundtrack,
    Screenshot,
    /// No category on the server: treated like `Game` for downloads.
    None,
}

/// Where a save version came from (design 03 §3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveSource {
    Session,
    Download,
    Adopted,
    Restore,
    Import,
}

/// A save line key: `autosave`, `hardcore`, or a named playthrough.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Slot(pub String);

impl Slot {
    pub const AUTOSAVE: &'static str = "autosave";
    pub const HARDCORE: &'static str = "hardcore";

    pub fn autosave() -> Self {
        Self(Self::AUTOSAVE.to_owned())
    }
}

/// Save lineage: which emulator wrote it and with which extension (design 03 §3.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Lineage {
    /// RetroArch: libretro core id (`snes9x`); standalone: catalog emulator id.
    pub emulator: String,
    /// File extension without the dot (`srm`), or `zip` for multi-file units.
    pub ext: String,
}

/// A user's choice on a save conflict (design 03 §3.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictChoice {
    KeepMine,
    UseTheirs,
    KeepBoth,
}

/// Where in the game's life cycle a conflict was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictContext {
    PreLaunch,
    SessionEnd,
    Background,
}

/// The operating system RommDeck is running on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Android,
    Windows,
    Macos,
    Linux,
    Ios,
}

impl Os {
    pub const fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else {
            Self::Linux
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_state_round_trips() {
        for s in [
            InstallState::NotInstalled,
            InstallState::Queued,
            InstallState::Downloading,
            InstallState::Paused,
            InstallState::Verifying,
            InstallState::Extracting,
            InstallState::Installed,
            InstallState::Failed,
            InstallState::Missing,
            InstallState::Orphaned,
        ] {
            assert_eq!(InstallState::parse(s.as_str()), Some(s));
        }
    }
}
