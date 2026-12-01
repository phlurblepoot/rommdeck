//! What the sync engine needs from a RomM server, as rd-sync's own types.
//!
//! The integration layer implements [`SaveServer`] on top of the `rd-romm`
//! HTTP client; tests use [`crate::fake::FakeSaveServer`]. The trait returns
//! boxed futures so it stays object-safe (`Arc<dyn SaveServer>`).
//!
//! Mapping to RomM's API (docs/research/romm-api.md §5–6):
//!
//! | Method | RomM |
//! |---|---|
//! | [`SaveServer::negotiate`] | `POST /api/sync/negotiate` |
//! | [`SaveServer::upload_save`] | `POST /api/saves?rom_id&slot&emulator&device_id&content_hash&overwrite&autocleanup&autocleanup_limit` (multipart `saveFile`); 409 → [`ServerError::Conflict`] |
//! | [`SaveServer::download_save`] | `GET /api/saves/{id}/content?device_id&optimistic=false` |
//! | [`SaveServer::ack_download`] | `POST /api/saves/{id}/downloaded {device_id, content_hash}` |
//! | [`SaveServer::list_saves`] | `GET /api/saves?rom_id&device_id` |
//! | [`SaveServer::complete_session`] | `POST /api/sync/sessions/{id}/complete` |
//! | [`SaveServer::list_states`] / [`SaveServer::upload_state`] / [`SaveServer::download_state`] | `GET /api/states?rom_id`, `POST /api/states`, `GET /api/states/{id}/content` |
//! | [`SaveServer::post_play_sessions`] | `POST /api/play-sessions` |
//! | [`SaveServer::list_channels`] (5.5) | `GET /api/channels?rom_file_id=…&device_id` |
//! | [`SaveServer::create_channel`] (5.5) | `POST /api/channels {rom_file_id, label, id}` |
//! | [`SaveServer::push_snapshot`] (5.5) | `POST /api/snapshots?device_id` (multipart `manifest` + parts); 400 `missing`, 409 branched |
//! | [`SaveServer::get_snapshot`] (5.5) | `GET /api/snapshots/{id}?device_id&hold=` |

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use chrono::{DateTime, Utc};
use rd_model::GameId;
use serde::{Deserialize, Serialize};

use crate::decision::ServerVerdict;

/// A boxed, sendable future (what `async-trait` would generate).
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServerError {
    /// No answer: no network, DNS, TLS, timeout, or the connection dropped.
    /// The server's state is unknown (design 03 §3.2 rule 5).
    #[error("server unreachable: {0}")]
    Offline(String),
    /// 401: stop syncing, keep the queue, prompt to reconnect (§3.18).
    #[error("not authorised")]
    Unauthorized,
    #[error("not found: {0}")]
    NotFound(String),
    /// 409 on an upload: the slot moved past this device's baseline.
    #[error("conflict: {0}")]
    Conflict(String),
    /// The server does not offer this (e.g. 5.5 calls on a 5.4 server).
    #[error("not supported by this server")]
    Unsupported,
    #[error("HTTP {status}: {message}")]
    Http { status: u16, message: String },
    #[error("unexpected response: {0}")]
    Protocol(String),
}

pub type ServerResult<T> = Result<T, ServerError>;

/// What the server supports, from `GET /api/heartbeat`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ServerCapabilities {
    /// RomM 5.5 channels and snapshots (`SAVE_SYNC` in the heartbeat).
    pub snapshots: bool,
}

// ---------------------------------------------------------------- 5.4 saves

/// One save the client holds, as sent to negotiate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientSave {
    pub rom_id: GameId,
    pub file_name: String,
    pub slot: String,
    pub emulator: String,
    pub content_hash: String,
    /// When this device produced its copy (the vault version's time). RomM
    /// uses it; RommDeck does not (§3.2 rule 6).
    pub updated_at: DateTime<Utc>,
    pub file_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NegotiateRequest {
    pub device_id: String,
    pub saves: Vec<ClientSave>,
    /// Read-only scope (≤ 500). Always sent, so the server never offers the
    /// whole library.
    pub rom_ids: Option<Vec<GameId>>,
    /// Only pair or offer saves these emulators wrote.
    pub emulators: Option<Vec<String>>,
    pub restore_unlisted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NegotiateAction {
    Upload,
    Download,
    Conflict,
    NoOp,
    Delete,
}

impl From<NegotiateAction> for ServerVerdict {
    fn from(a: NegotiateAction) -> Self {
        match a {
            NegotiateAction::Upload => ServerVerdict::Upload,
            NegotiateAction::Download => ServerVerdict::Download,
            NegotiateAction::Conflict => ServerVerdict::Conflict,
            NegotiateAction::NoOp => ServerVerdict::NoOp,
            NegotiateAction::Delete => ServerVerdict::Delete,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncOperation {
    pub action: NegotiateAction,
    pub rom_id: GameId,
    pub save_id: Option<i64>,
    pub file_name: String,
    pub slot: Option<String>,
    pub emulator: Option<String>,
    pub reason: String,
    pub server_updated_at: Option<DateTime<Utc>>,
    pub server_content_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NegotiateResponse {
    pub session_id: i64,
    pub operations: Vec<SyncOperation>,
}

/// `POST /api/saves`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadSave {
    pub rom_id: GameId,
    pub slot: String,
    pub emulator: String,
    /// `<rom stem>.<ext>`; the server adds a datetime tag. Never used locally
    /// as a path.
    pub file_name: String,
    pub device_id: String,
    pub content_hash: String,
    /// `false` arms the server's guard: 409 when the slot moved past this
    /// device's baseline. Only "Keep mine" sends `true`.
    pub overwrite: bool,
    /// Ask the server to keep at most this many versions of the lineage.
    pub autocleanup_limit: Option<u32>,
    pub session_id: Option<i64>,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSyncInfo {
    pub device_id: String,
    pub device_name: Option<String>,
    pub last_synced_at: DateTime<Utc>,
    pub is_current: bool,
}

/// `SaveSchema`, reduced to what sync needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerSave {
    pub id: i64,
    pub rom_id: GameId,
    pub file_name: String,
    pub slot: Option<String>,
    pub emulator: Option<String>,
    pub content_hash: Option<String>,
    pub file_size_bytes: u64,
    pub updated_at: DateTime<Utc>,
    pub origin_device_id: Option<String>,
    pub device_syncs: Vec<DeviceSyncInfo>,
}

/// One play session for `POST /api/play-sessions` or session completion.
/// Times are whole seconds UTC so a retry is de-duplicated by the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySessionEntry {
    pub rom_id: GameId,
    pub save_slot: Option<String>,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CompleteSession {
    pub operations_completed: u32,
    pub operations_failed: u32,
    pub play_sessions: Vec<PlaySessionEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngestStatus {
    Created,
    /// Already on the server (same device, game and start time).
    Skipped,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestResult {
    pub index: usize,
    pub status: IngestStatus,
    pub id: Option<i64>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlaySessionIngest {
    pub results: Vec<IngestResult>,
    pub created_count: u32,
    pub skipped_count: u32,
}

// --------------------------------------------------------------- 5.4 states

/// `StateSchema`, reduced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerStateFile {
    pub id: i64,
    pub rom_id: GameId,
    pub file_name: String,
    pub emulator: Option<String>,
    pub core: Option<String>,
    pub content_hash: Option<String>,
    pub file_size_bytes: u64,
    pub updated_at: DateTime<Utc>,
    pub origin_device_id: Option<String>,
}

/// `POST /api/states` (upsert by file name; no history, no conflict check).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadState {
    pub rom_id: GameId,
    pub emulator: String,
    pub core: Option<String>,
    pub file_name: String,
    pub device_id: String,
    pub bytes: Vec<u8>,
}

// ------------------------------------------------------- 5.5 channels/snapshots

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotSave {
    /// Downloadable through [`SaveServer::download_save`].
    pub id: i64,
    pub content_hash: String,
    pub identity_hash: Option<String>,
    pub shape: Option<String>,
    pub file_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotStateRef {
    pub id: i64,
    pub content_hash: String,
    pub file_size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotKind {
    Channel,
    Branch,
    Archival,
}

/// `SnapshotSchema`, reduced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: i64,
    pub kind: SnapshotKind,
    pub channel_id: Option<String>,
    pub parent_snapshot_id: Option<i64>,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub is_hardcore: bool,
    pub created_at: DateTime<Utc>,
    pub save: Option<SnapshotSave>,
    /// `{core: {slot: state}}`.
    pub states: BTreeMap<String, BTreeMap<String, SnapshotStateRef>>,
}

/// `ChannelSchema`, reduced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    /// UUID (the client may choose it, so a channel made offline keeps its id).
    pub id: String,
    pub label: String,
    pub rom_file_id: i64,
    pub is_hardcore: bool,
    pub current_snapshot_id: Option<i64>,
    pub current: Option<Snapshot>,
}

/// `expected_current_id` in a push manifest: omitted, `null`, or an id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExpectedCurrent {
    /// Omitted: the server infers it from what this device holds.
    #[default]
    Infer,
    /// `null`: the channel is expected to be empty.
    Empty,
    Id(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestSave {
    pub hash: String,
    /// `SINGLE|MULTI|FOLDER`.
    pub shape: String,
    /// `native|neutral`.
    pub format: String,
}

/// The `manifest` part of a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotManifest {
    pub rom_file_id: i64,
    pub channel_id: Option<String>,
    pub label: Option<String>,
    pub expected_current_id: ExpectedCurrent,
    pub parent_snapshot_id: Option<i64>,
    pub save: Option<ManifestSave>,
    /// `{core: {slot: hash}}`. TODO(M4): RommDeck sends no states yet.
    pub states: BTreeMap<String, BTreeMap<String, String>>,
    pub is_hardcore: bool,
    /// Never set without the user's explicit choice (§3.13).
    pub approve_hardcore_downgrade: bool,
    pub emulator: Option<String>,
    pub core: Option<String>,
}

/// A content part of a push: `save`, `state:<core>:<slot>`, or a screenshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPart {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)] // one per push; boxing buys nothing
pub enum PushOutcome {
    /// 201: a new snapshot is the channel's current; this device holds it.
    Created(Snapshot),
    /// 200: the push equals the current snapshot.
    Unchanged(Snapshot),
    /// 400 `{missing: […]}`: re-send with only these parts.
    Missing(Vec<String>),
    /// 409: the channel moved; the push was kept as a branch.
    Branched {
        current: Option<Snapshot>,
        branch: Snapshot,
    },
    /// 409 `{hardcore_downgrade: true}`.
    HardcoreDowngrade,
}

/// The RomM server operations the sync engine uses.
///
/// Every call must fail with [`ServerError::Offline`] (not hang) when the
/// server cannot be reached; the engine adds its own time budget on top.
pub trait SaveServer: Send + Sync {
    fn capabilities(&self) -> ServerCapabilities;

    // 5.4 (and later)
    fn negotiate(&self, req: NegotiateRequest) -> BoxFuture<'_, ServerResult<NegotiateResponse>>;
    fn upload_save(&self, req: UploadSave) -> BoxFuture<'_, ServerResult<ServerSave>>;
    /// Always non-optimistic: the baseline moves only with [`Self::ack_download`].
    fn download_save(
        &self,
        save_id: i64,
        device_id: String,
        session_id: Option<i64>,
    ) -> BoxFuture<'_, ServerResult<Vec<u8>>>;
    fn ack_download(
        &self,
        save_id: i64,
        device_id: String,
        content_hash: String,
    ) -> BoxFuture<'_, ServerResult<()>>;
    fn list_saves(
        &self,
        rom_id: GameId,
        device_id: String,
    ) -> BoxFuture<'_, ServerResult<Vec<ServerSave>>>;
    fn complete_session(
        &self,
        session_id: i64,
        body: CompleteSession,
    ) -> BoxFuture<'_, ServerResult<Option<PlaySessionIngest>>>;
    fn list_states(&self, rom_id: GameId) -> BoxFuture<'_, ServerResult<Vec<ServerStateFile>>>;
    fn upload_state(&self, req: UploadState) -> BoxFuture<'_, ServerResult<ServerStateFile>>;
    fn download_state(&self, state_id: i64) -> BoxFuture<'_, ServerResult<Vec<u8>>>;
    fn post_play_sessions(
        &self,
        device_id: String,
        sessions: Vec<PlaySessionEntry>,
    ) -> BoxFuture<'_, ServerResult<PlaySessionIngest>>;

    // 5.5 (only called when `capabilities().snapshots`)
    fn list_channels(
        &self,
        _rom_file_ids: Vec<i64>,
        _device_id: String,
    ) -> BoxFuture<'_, ServerResult<Vec<Channel>>> {
        Box::pin(async { Err(ServerError::Unsupported) })
    }
    fn create_channel(
        &self,
        _rom_file_id: i64,
        _label: String,
        _id: String,
    ) -> BoxFuture<'_, ServerResult<Channel>> {
        Box::pin(async { Err(ServerError::Unsupported) })
    }
    fn push_snapshot(
        &self,
        _device_id: String,
        _manifest: SnapshotManifest,
        _parts: Vec<SnapshotPart>,
    ) -> BoxFuture<'_, ServerResult<PushOutcome>> {
        Box::pin(async { Err(ServerError::Unsupported) })
    }
    fn get_snapshot(
        &self,
        _id: i64,
        _device_id: String,
        _hold: bool,
    ) -> BoxFuture<'_, ServerResult<Snapshot>> {
        Box::pin(async { Err(ServerError::Unsupported) })
    }
    /// `PATCH /api/snapshots/{id} {is_pinned}`: pin or unpin a snapshot for
    /// this user, so the server's retention keeps it (design 03 §3.13).
    fn pin_snapshot(&self, _id: i64, _pinned: bool) -> BoxFuture<'_, ServerResult<()>> {
        Box::pin(async { Err(ServerError::Unsupported) })
    }
}
