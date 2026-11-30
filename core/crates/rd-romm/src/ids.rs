//! Ids of RomM objects that only the API layer deals with. Library ids
//! (`GameId`, `PlatformId`, `FileId`, `CollectionId`, `DeviceId`) live in `rd-model`.

use serde::{Deserialize, Serialize};

macro_rules! int_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub i64);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

int_id!(
    /// A save row on the server (`/api/saves/{id}`).
    SaveId
);
int_id!(
    /// A save-state row on the server (`/api/states/{id}`).
    StateId
);
int_id!(
    /// A snapshot (RomM 5.5+).
    SnapshotId
);
int_id!(
    /// A sync session opened by `POST /api/sync/negotiate`.
    SyncSessionId
);
int_id!(
    /// A play-session row.
    PlaySessionId
);
int_id!(
    /// A client API token row (not the secret).
    TokenId
);
int_id!(
    /// A firmware (BIOS) file.
    FirmwareId
);
int_id!(
    /// A RomM user.
    UserId
);

/// A save channel (RomM 5.5+): one playthrough of one ROM file. The client may
/// choose the id (a UUIDv7) so a channel created offline keeps its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChannelId(pub uuid::Uuid);

impl ChannelId {
    /// A new time-ordered id for a channel this device creates.
    pub fn new_v7() -> Self {
        Self(uuid::Uuid::now_v7())
    }
}

impl std::fmt::Display for ChannelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
