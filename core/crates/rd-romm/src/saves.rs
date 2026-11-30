//! Saves, states and negotiate-based sync: the RomM 5.4 API (design 03 §3.12).
//!
//! These routes exist on 5.4 and 5.5. On 5.5 a slotted save upload into a
//! channel-backed slot becomes the channel's next snapshot, so both APIs stay
//! consistent; see [`crate::snapshots`] for the 5.5 path.
//!
//! The legacy `/saves` routes do not infer the device from a device-bound
//! token: pass `device_id` explicitly.

use chrono::{DateTime, Utc};
use rd_model::{DeviceId, GameId, PlatformId};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::client::{Query, RommClient};
use crate::download::{Download, DownloadRequest};
use crate::error::Result;
use crate::ids::{ChannelId, SaveId, StateId, SyncSessionId};
use crate::play::{PlaySessionEntry, PlaySessionIngest};
use crate::time;
use crate::upload::UploadFile;

/// How one device last synced a save (`device_syncs[]`, with `device_id=`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DeviceSync {
    #[serde(deserialize_with = "crate::de::nullable")]
    pub device_id: String,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub device_name: Option<String>,
    #[serde(with = "time::opt")]
    pub last_synced_at: Option<DateTime<Utc>>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub is_untracked: bool,
    /// The device holds the slot's newest version.
    #[serde(deserialize_with = "crate::de::nullable")]
    pub is_current: bool,
}

/// A save on the server.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Save {
    pub id: SaveId,
    #[serde(default)]
    pub rom_id: Option<GameId>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub user_id: Option<i64>,
    /// The stored name; a slotted upload gets a ` [YYYY-MM-DD_HH-MM-SS-mmm]`
    /// tag in server local time. Never use it as a local path.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name_no_tags: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name_no_ext: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_extension: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_size_bytes: i64,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator: Option<String>,
    /// `autosave`, a named slot, or `None` for an archival save.
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub slot: Option<String>,
    /// MD5 of the bytes (for a zip, of its sorted `name:md5` lines).
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub content_hash: Option<String>,
    /// The device that uploaded it.
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub origin_device_id: Option<String>,
    /// The channel holding it (5.5); such a save is immutable.
    #[serde(default, deserialize_with = "crate::de::lenient_enum")]
    pub channel_id: Option<ChannelId>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_public: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_favorite: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub labels: Vec<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub device_syncs: Vec<DeviceSync>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// A save state on the server.
///
/// RomM 5.4.1 does not report `content_hash` or `origin_device_id` for
/// states (both arrive with 5.5); compare by downloading and hashing there.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct State {
    pub id: StateId,
    #[serde(default)]
    pub rom_id: Option<GameId>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name_no_ext: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_extension: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_size_bytes: i64,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub core: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub content_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub origin_device_id: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_enum")]
    pub channel_id: Option<ChannelId>,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// Filters for `GET /api/saves`. There is no paging and no `updated_after`.
#[derive(Debug, Clone, Default)]
pub struct SaveQuery {
    pub rom_id: Option<GameId>,
    /// At most 500.
    pub rom_ids: Vec<GameId>,
    pub platform_id: Option<PlatformId>,
    /// With a device, each save lists `device_syncs` (needs `devices.read`).
    pub device_id: Option<DeviceId>,
    pub slot: Option<String>,
}

/// Filters for `GET /api/states`.
#[derive(Debug, Clone, Default)]
pub struct StateQuery {
    pub rom_id: Option<GameId>,
    /// At most 500.
    pub rom_ids: Vec<GameId>,
    pub platform_id: Option<PlatformId>,
}

/// `POST /api/saves`: upload a save.
#[derive(Debug, Clone)]
pub struct SaveUpload {
    pub rom_id: GameId,
    /// The save; its name is `<rom stem>.<ext>` (the server tags slotted names).
    pub file: UploadFile,
    pub screenshot: Option<UploadFile>,
    /// `autosave` for the default line; `None` uploads an archival save.
    pub slot: Option<String>,
    /// The lineage's emulator label. Keep it constant for a line.
    pub emulator: Option<String>,
    pub emulator_version: Option<String>,
    pub core: Option<String>,
    pub core_version: Option<String>,
    /// This device; with `overwrite = false` the server answers 409 when the
    /// slot moved past this device's last sync.
    pub device_id: Option<DeviceId>,
    /// MD5 of the local copy, recorded as this device's baseline.
    pub content_hash: Option<String>,
    pub session_id: Option<SyncSessionId>,
    /// Replace even if the slot moved ("Keep mine").
    pub overwrite: bool,
    /// Prune older versions in the slot after the upload.
    pub autocleanup: bool,
    pub autocleanup_limit: Option<u32>,
}

impl SaveUpload {
    /// A slotted upload for `device_id` with conflict detection on.
    pub fn new(rom_id: GameId, file: UploadFile) -> Self {
        Self {
            rom_id,
            file,
            screenshot: None,
            slot: Some("autosave".into()),
            emulator: None,
            emulator_version: None,
            core: None,
            core_version: None,
            device_id: None,
            content_hash: None,
            session_id: None,
            overwrite: false,
            autocleanup: false,
            autocleanup_limit: None,
        }
    }
}

/// `POST /api/states`: upload a state. RomM keys states by file name and
/// overwrites in place; there is no history or conflict check before 5.5.
#[derive(Debug, Clone)]
pub struct StateUpload {
    pub rom_id: GameId,
    pub file: UploadFile,
    pub screenshot: Option<UploadFile>,
    pub emulator: Option<String>,
    pub emulator_version: Option<String>,
    pub core: Option<String>,
    pub core_version: Option<String>,
    pub device_id: Option<DeviceId>,
}

/// Options for `GET /api/saves/{id}/content`.
#[derive(Debug, Clone, Default)]
pub struct SaveDownloadOptions {
    /// Record the sync for this device.
    pub device_id: Option<DeviceId>,
    pub session_id: Option<SyncSessionId>,
    /// `true` marks the device synced as soon as the file is served. RommDeck
    /// sends `false` and confirms with [`RommClient::confirm_save_downloaded`]
    /// after writing the file.
    pub optimistic: bool,
}

/// One local save in a negotiate request.
#[derive(Debug, Clone, Serialize)]
pub struct ClientSave {
    pub rom_id: GameId,
    pub file_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emulator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    #[serde(with = "time::required")]
    pub updated_at: DateTime<Utc>,
    pub file_size_bytes: i64,
}

/// `POST /api/sync/negotiate`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct NegotiateRequest {
    /// Optional with a device-bound token.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<DeviceId>,
    pub saves: Vec<ClientSave>,
    /// Offer downloads only for these ROMs (read-only scope, ≤ 500).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rom_ids: Option<Vec<GameId>>,
    /// Re-offer server saves this device synced before but no longer lists.
    pub restore_unlisted: bool,
    /// Only pair or offer saves these emulators wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emulators: Option<Vec<String>>,
    /// 5.5: snapshot saves recorded with a core are offered only to clients listing it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cores: Option<Vec<String>>,
}

/// What the server wants done with one save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncAction {
    Upload,
    Download,
    Conflict,
    Delete,
    NoOp,
    /// An action this client version does not know.
    #[serde(other)]
    Unknown,
}

/// One operation of a negotiate answer.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SyncOperation {
    pub action: SyncAction,
    pub rom_id: GameId,
    #[serde(default)]
    pub save_id: Option<SaveId>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub slot: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator: Option<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub reason: String,
    #[serde(default, with = "time::opt")]
    pub server_updated_at: Option<DateTime<Utc>>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub server_content_hash: Option<String>,
}

/// The answer to `POST /api/sync/negotiate`. It opens a sync session; close
/// it with [`RommClient::complete_sync_session`].
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NegotiateResponse {
    pub session_id: SyncSessionId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub operations: Vec<SyncOperation>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub total_upload: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub total_download: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub total_conflict: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub total_no_op: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub total_delete: i64,
}

/// `POST /api/sync/sessions/{id}/complete`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncComplete {
    pub operations_completed: u32,
    pub operations_failed: u32,
    /// Play time to ingest with the session (≤ 100; needs `roms.user.write`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_sessions: Option<Vec<PlaySessionEntry>>,
}

/// Where a sync session is in its life cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncSessionStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    Cancelled,
    /// A status this client version does not know.
    #[default]
    Unknown,
}

fn session_status<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<SyncSessionStatus, D::Error> {
    let raw: Option<String> = Option::deserialize(d)?;
    Ok(
        match raw.unwrap_or_default().to_ascii_lowercase().as_str() {
            "pending" => SyncSessionStatus::Pending,
            "in_progress" => SyncSessionStatus::InProgress,
            "completed" => SyncSessionStatus::Completed,
            "failed" => SyncSessionStatus::Failed,
            "cancelled" | "canceled" => SyncSessionStatus::Cancelled,
            _ => SyncSessionStatus::Unknown,
        },
    )
}

/// A sync session.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SyncSession {
    pub id: SyncSessionId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub device_id: String,
    /// RomM sends it upper-case (`COMPLETED`); any case is accepted.
    #[serde(default, deserialize_with = "session_status")]
    pub status: SyncSessionStatus,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub operations_planned: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub operations_completed: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub operations_failed: i64,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub error_message: Option<String>,
    #[serde(default, with = "time::opt")]
    pub initiated_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub completed_at: Option<DateTime<Utc>>,
}

/// The answer to completing a sync session.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SyncCompleteResponse {
    pub session: SyncSession,
    #[serde(default)]
    pub play_session_ingest: Option<PlaySessionIngest>,
}

impl RommClient {
    /// `GET /api/saves`: the user's saves, optionally narrowed. Unpaginated.
    pub async fn saves(&self, query: &SaveQuery) -> Result<Vec<Save>> {
        let mut q = Query::new();
        q.opt("rom_id", query.rom_id.map(|r| r.0));
        q.many("rom_ids", query.rom_ids.iter().map(|r| r.0));
        q.opt("platform_id", query.platform_id.map(|p| p.0));
        q.opt("device_id", query.device_id.as_ref().map(|d| d.0.as_str()));
        q.opt("slot", query.slot.as_deref());
        let rb = self.get(self.api(&["saves"])).query(q.as_slice());
        self.call_json(rb, "saves").await
    }

    /// `GET /api/saves/{id}`.
    pub async fn save(&self, id: SaveId, device_id: Option<&DeviceId>) -> Result<Save> {
        let mut q = Query::new();
        q.opt("device_id", device_id.map(|d| d.0.as_str()));
        let rb = self
            .get(self.api(&["saves", &id.to_string()]))
            .query(q.as_slice());
        self.call_json(rb, "save").await
    }

    /// `POST /api/saves` (multipart `saveFile`). A 409 comes back as
    /// [`crate::RommError::Conflict`]: the slot moved since this device's
    /// last sync (including a first upload into a slot another device filled).
    /// Uploading content the slot already holds promotes that version
    /// instead of adding one, so retries are safe.
    pub async fn upload_save(&self, upload: &SaveUpload) -> Result<Save> {
        let mut q = Query::new();
        q.push("rom_id", upload.rom_id.0);
        q.opt("slot", upload.slot.as_deref());
        q.opt("emulator", upload.emulator.as_deref());
        q.opt("emulator_version", upload.emulator_version.as_deref());
        q.opt("core", upload.core.as_deref());
        q.opt("core_version", upload.core_version.as_deref());
        q.opt("device_id", upload.device_id.as_ref().map(|d| d.0.as_str()));
        q.opt("content_hash", upload.content_hash.as_deref());
        q.opt("session_id", upload.session_id.map(|s| s.0));
        q.flag("overwrite", upload.overwrite);
        if upload.autocleanup {
            q.flag("autocleanup", true);
            q.opt("autocleanup_limit", upload.autocleanup_limit);
        }
        let (part, mut len) = upload.file.source.part(&upload.file.file_name).await?;
        let mut form = reqwest::multipart::Form::new()
            .percent_encode_noop()
            .part("saveFile", part);
        if let Some(shot) = &upload.screenshot {
            let (p, l) = shot.source.part(&shot.file_name).await?;
            len += l;
            form = form.part("screenshotFile", p);
        }
        let rb = self
            .post(self.api(&["saves"]))
            .timeout(self.upload_timeout(len))
            .query(q.as_slice())
            .multipart(form);
        self.call_json(rb, "save").await
    }

    /// `GET /api/saves/{id}/content`: download a save's bytes.
    pub async fn download_save(
        &self,
        id: SaveId,
        options: &SaveDownloadOptions,
    ) -> Result<Download> {
        let mut url = self.api(&["saves", &id.to_string(), "content"]);
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(d) = &options.device_id {
                pairs.append_pair("device_id", &d.0);
            }
            if let Some(s) = options.session_id {
                pairs.append_pair("session_id", &s.to_string());
            }
            pairs.append_pair(
                "optimistic",
                if options.optimistic { "true" } else { "false" },
            );
        }
        self.open_download(url, &DownloadRequest::full()).await
    }

    /// `POST /api/saves/{id}/downloaded`: confirm a non-optimistic download
    /// and record `content_hash` as this device's baseline.
    pub async fn confirm_save_downloaded(
        &self,
        id: SaveId,
        device_id: &DeviceId,
        content_hash: Option<&str>,
    ) -> Result<Save> {
        let rb = self
            .post(self.api(&["saves", &id.to_string(), "downloaded"]))
            .json(&json!({ "device_id": device_id.0, "content_hash": content_hash }));
        self.call_json(rb, "save").await
    }

    /// `POST /api/saves/delete`. Deleting a slotted save leaves a tombstone.
    pub async fn delete_saves(&self, ids: &[SaveId]) -> Result<Vec<SaveId>> {
        let rb = self
            .post(self.api(&["saves", "delete"]))
            .json(&json!({ "saves": ids }));
        self.call_json(rb, "deleted saves").await
    }

    /// `POST /api/sync/negotiate`: compare local saves with the server.
    /// Saves only; states are not negotiated.
    pub async fn negotiate(&self, request: &NegotiateRequest) -> Result<NegotiateResponse> {
        let rb = self.post(self.api(&["sync", "negotiate"])).json(request);
        self.call_json(rb, "negotiate").await
    }

    /// `POST /api/sync/sessions/{id}/complete`: close a sync session,
    /// optionally ingesting play sessions.
    pub async fn complete_sync_session(
        &self,
        id: SyncSessionId,
        complete: &SyncComplete,
    ) -> Result<SyncCompleteResponse> {
        let rb = self
            .post(self.api(&["sync", "sessions", &id.to_string(), "complete"]))
            .json(complete);
        self.call_json(rb, "sync session").await
    }

    /// `GET /api/states`: the user's states. Unpaginated.
    pub async fn states(&self, query: &StateQuery) -> Result<Vec<State>> {
        let mut q = Query::new();
        q.opt("rom_id", query.rom_id.map(|r| r.0));
        q.many("rom_ids", query.rom_ids.iter().map(|r| r.0));
        q.opt("platform_id", query.platform_id.map(|p| p.0));
        let rb = self.get(self.api(&["states"])).query(q.as_slice());
        self.call_json(rb, "states").await
    }

    /// `POST /api/states` (multipart `stateFile`). Same file name means the
    /// server copy is overwritten. A state held by a channel answers 409.
    pub async fn upload_state(&self, upload: &StateUpload) -> Result<State> {
        let mut q = Query::new();
        q.push("rom_id", upload.rom_id.0);
        q.opt("emulator", upload.emulator.as_deref());
        q.opt("emulator_version", upload.emulator_version.as_deref());
        q.opt("core", upload.core.as_deref());
        q.opt("core_version", upload.core_version.as_deref());
        q.opt("device_id", upload.device_id.as_ref().map(|d| d.0.as_str()));
        let (part, mut len) = upload.file.source.part(&upload.file.file_name).await?;
        let mut form = reqwest::multipart::Form::new()
            .percent_encode_noop()
            .part("stateFile", part);
        if let Some(shot) = &upload.screenshot {
            let (p, l) = shot.source.part(&shot.file_name).await?;
            len += l;
            form = form.part("screenshotFile", p);
        }
        let rb = self
            .post(self.api(&["states"]))
            .timeout(self.upload_timeout(len))
            .query(q.as_slice())
            .multipart(form);
        self.call_json(rb, "state").await
    }

    /// `GET /api/states/{id}/content`: download a state's bytes.
    pub async fn download_state(&self, id: StateId) -> Result<Download> {
        let url = self.api(&["states", &id.to_string(), "content"]);
        self.open_download(url, &DownloadRequest::full()).await
    }

    /// `POST /api/states/delete`.
    pub async fn delete_states(&self, ids: &[StateId]) -> Result<Vec<StateId>> {
        let rb = self
            .post(self.api(&["states", "delete"]))
            .json(&json!({ "states": ids }));
        self.call_json(rb, "deleted states").await
    }
}
