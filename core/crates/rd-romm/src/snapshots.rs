//! Channels and snapshots: the RomM 5.5 save-sync API (design 03 §3.13).
//!
//! Use it when [`crate::ServerInfo::save_sync_v2`] is true. A channel is one
//! playthrough of one ROM file; a snapshot is an immutable checkpoint of an
//! optional save plus a bank of states `{core: {slot: state}}`.
//!
//! A push sends a JSON manifest first. Content is de-duplicated by hash, so
//! the server answers `400 {missing: [...]}` for parts it lacks and the push
//! is re-sent with only those parts. A stale push is never lost: it is stored
//! as a branch and answered with 409, reported here as
//! [`PushOutcome::Branched`].

use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Utc};
use rd_model::{DeviceId, FileId, GameId, PlatformId};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::client::{Query, RommClient};
use crate::de::Tri;
use crate::error::{Result, RommError};
use crate::ids::{ChannelId, SaveId, SnapshotId, StateId};
use crate::time;
use crate::upload::UploadFile;

/// How many `rom_file_id`s go into one `GET /api/channels` (keeps URLs short).
pub const CHANNEL_QUERY_BATCH: usize = 200;

/// A snapshot's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotKind {
    /// On a channel's main line.
    Channel,
    /// A stale push kept aside (expires after the branch lifetime).
    Branch,
    /// Kept after its channel was deleted, or pinned.
    Archival,
    #[serde(other)]
    Unknown,
}

/// How a save unit travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SaveShape {
    /// One raw file.
    Single,
    /// Several files, sent as a zip.
    Multi,
    /// A folder, sent as a zip.
    Folder,
}

/// Whether a save is in the emulator's own format or sigil's neutral one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveFormat {
    Native,
    Neutral,
}

/// Why a push became a branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictReason {
    /// The channel moved on from the current the push built on.
    Moved,
    /// The push built on an older snapshot than the current.
    MovedFromOlder,
    #[serde(other)]
    Unknown,
}

/// A device reference inside a snapshot.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DeviceRef {
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub id: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub name: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub client: Option<String>,
    /// The device belongs to the caller.
    #[serde(deserialize_with = "crate::de::nullable")]
    pub is_own: bool,
}

/// A device that holds a snapshot.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HeldBy {
    #[serde(deserialize_with = "crate::de::nullable")]
    pub device: DeviceRef,
    #[serde(with = "time::opt")]
    pub synced_at: Option<DateTime<Utc>>,
}

/// The save inside a snapshot. Download its bytes with
/// [`RommClient::download_save`].
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SnapshotSave {
    pub id: SaveId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_size_bytes: i64,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub content_hash: Option<String>,
    /// The hash without clock members, computed by the server.
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub identity_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_enum")]
    pub shape: Option<SaveShape>,
    #[serde(default, deserialize_with = "crate::de::lenient_enum")]
    pub format: Option<SaveFormat>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator_version: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub core: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub core_version: Option<String>,
}

/// A state inside a snapshot. Download it with [`RommClient::download_state`].
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SnapshotState {
    pub id: StateId,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub file_size_bytes: i64,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub content_hash: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator_version: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub core_version: Option<String>,
}

/// A snapshot.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Snapshot {
    pub id: SnapshotId,
    /// `sha256:<hex>` over the resolved content.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub digest: String,
    #[serde(default = "unknown_kind", deserialize_with = "kind_or_unknown")]
    pub kind: SnapshotKind,
    #[serde(default)]
    pub parent_snapshot_id: Option<SnapshotId>,
    #[serde(default, deserialize_with = "crate::de::lenient_enum")]
    pub channel_id: Option<ChannelId>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    pub author_user_id: Option<i64>,
    #[serde(default)]
    pub device: Option<DeviceRef>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub emulator: Option<String>,
    #[serde(default)]
    pub rom_id: Option<GameId>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub rom_sha1: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub save_target: Option<String>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_hardcore: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_pinned: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub pin_count: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_public: bool,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub held_by: Vec<HeldBy>,
    #[serde(default)]
    pub save: Option<SnapshotSave>,
    /// `{core: {slot: state}}`.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub states: BTreeMap<String, BTreeMap<String, SnapshotState>>,
}

fn unknown_kind() -> SnapshotKind {
    SnapshotKind::Unknown
}

fn kind_or_unknown<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<SnapshotKind, D::Error> {
    Ok(crate::de::lenient_enum(d)?.unwrap_or(SnapshotKind::Unknown))
}

/// A channel with its current snapshot inline.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Channel {
    pub id: ChannelId,
    /// `default` is the autosave line.
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub label: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_public: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_hardcore: bool,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub is_own: bool,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub owner_username: Option<String>,
    #[serde(default)]
    pub current_snapshot_id: Option<SnapshotId>,
    #[serde(default)]
    pub rom_id: Option<GameId>,
    /// `None` when the ROM was removed (a detached channel).
    #[serde(default)]
    pub rom_file_id: Option<FileId>,
    #[serde(default)]
    pub current: Option<Snapshot>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub snapshot_count: i64,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

/// Which channels to list.
#[derive(Debug, Clone, Default)]
pub struct ChannelQuery {
    /// The caller's channels on these ROM files (batched automatically).
    pub rom_file_ids: Vec<FileId>,
    /// Channels named by id (including other users' public ones).
    pub channel_ids: Vec<ChannelId>,
    /// The caller's detached channels on this platform.
    pub detached_platform_id: Option<PlatformId>,
    /// Record what this device has seen (defaults to the token's device).
    pub device_id: Option<DeviceId>,
}

/// The save part of a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ManifestSave {
    /// Carry the parent's save (the field is left out).
    #[default]
    Carry,
    /// No save in this snapshot (`null`).
    None,
    /// New save content, identified by its MD5 content hash.
    Hash {
        hash: String,
        shape: SaveShape,
        format: SaveFormat,
    },
    /// Copy one of the user's existing saves in.
    CopyOf(SaveId),
}

impl ManifestSave {
    fn to_tri(&self) -> Tri<serde_json::Value> {
        match self {
            Self::Carry => Tri::Omit,
            Self::None => Tri::Null,
            Self::Hash {
                hash,
                shape,
                format,
            } => Tri::Value(json!({ "hash": hash, "shape": shape, "format": format })),
            Self::CopyOf(id) => Tri::Value(json!({ "copy_of": id })),
        }
    }
}

/// The manifest of a snapshot push.
#[derive(Debug, Clone)]
pub struct SnapshotManifest {
    pub rom_file_id: FileId,
    /// The channel to write; `None` with a `label` finds or creates one.
    pub channel_id: Option<ChannelId>,
    pub label: Option<String>,
    /// Optimistic concurrency: `Value(id)` = the snapshot this device holds,
    /// `Null` = expect an empty channel, `Omit` = let the server infer it.
    pub expected_current_id: Tri<SnapshotId>,
    /// `Omit` carries from the expected current.
    pub parent_snapshot_id: Tri<SnapshotId>,
    pub save: ManifestSave,
    /// `{core: {slot: md5}}`. A listed core replaces the parent's bank for
    /// that core; an empty map for a core deletes it.
    pub states: BTreeMap<String, BTreeMap<String, String>>,
    pub is_hardcore: bool,
    /// Never set without the user's explicit choice.
    pub approve_hardcore_downgrade: bool,
    pub emulator: Option<String>,
    pub emulator_version: Option<String>,
    pub core: Option<String>,
    pub core_version: Option<String>,
}

impl SnapshotManifest {
    /// A manifest for `rom_file_id` that carries everything from the parent
    /// and lets the server infer the expected current.
    pub fn new(rom_file_id: FileId) -> Self {
        Self {
            rom_file_id,
            channel_id: None,
            label: None,
            expected_current_id: Tri::Omit,
            parent_snapshot_id: Tri::Omit,
            save: ManifestSave::Carry,
            states: BTreeMap::new(),
            is_hardcore: false,
            approve_hardcore_downgrade: false,
            emulator: None,
            emulator_version: None,
            core: None,
            core_version: None,
        }
    }
}

#[derive(Serialize)]
struct ManifestJson<'a> {
    rom_file_id: FileId,
    #[serde(skip_serializing_if = "Option::is_none")]
    channel_id: Option<ChannelId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<&'a str>,
    #[serde(skip_serializing_if = "Tri::is_omitted")]
    expected_current_id: Tri<SnapshotId>,
    #[serde(skip_serializing_if = "Tri::is_omitted")]
    parent_snapshot_id: Tri<SnapshotId>,
    #[serde(skip_serializing_if = "Tri::is_omitted")]
    save: Tri<serde_json::Value>,
    states: &'a BTreeMap<String, BTreeMap<String, String>>,
    is_hardcore: bool,
    approve_hardcore_downgrade: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    emulator: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    emulator_version: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    core: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    core_version: Option<&'a str>,
}

impl SnapshotManifest {
    /// The manifest as the server's JSON.
    pub fn to_json(&self) -> serde_json::Value {
        let m = ManifestJson {
            rom_file_id: self.rom_file_id,
            channel_id: self.channel_id,
            label: self.label.as_deref(),
            expected_current_id: self.expected_current_id,
            parent_snapshot_id: self.parent_snapshot_id,
            save: self.save.to_tri(),
            states: &self.states,
            is_hardcore: self.is_hardcore,
            approve_hardcore_downgrade: self.approve_hardcore_downgrade,
            emulator: self.emulator.as_deref(),
            emulator_version: self.emulator_version.as_deref(),
            core: self.core.as_deref(),
            core_version: self.core_version.as_deref(),
        };
        serde_json::to_value(m).unwrap_or_default()
    }
}

/// A snapshot push: the manifest plus the content the server may ask for.
#[derive(Debug, Clone)]
pub struct SnapshotPush {
    /// The pushing device (defaults to the token's device).
    pub device_id: Option<DeviceId>,
    pub manifest: SnapshotManifest,
    /// The save bytes (part `save`). MULTI and FOLDER saves travel as a zip.
    pub save: Option<UploadFile>,
    pub save_screenshot: Option<UploadFile>,
    /// State bytes by `(core, slot)` (part `state:<core>:<slot>`).
    pub states: BTreeMap<(String, String), UploadFile>,
    /// State screenshots by `(core, slot)`.
    pub state_screenshots: BTreeMap<(String, String), UploadFile>,
    /// Send every content part with the first request instead of the
    /// manifest alone. Saves a round trip when the content is surely new.
    pub upload_eagerly: bool,
}

/// How a snapshot push ended.
#[derive(Debug, Clone)]
pub enum PushOutcome {
    /// 201: a new snapshot is the channel's current one.
    Created(Snapshot),
    /// 200: the content equals the current snapshot; nothing changed.
    Unchanged(Snapshot),
    /// 409: the channel moved on. The push was stored as `branch`;
    /// `current` is the channel's current snapshot.
    Branched {
        current: Option<Box<Snapshot>>,
        branch: Box<Snapshot>,
        reason: ConflictReason,
    },
    /// 409: the push would replace a hardcore save with a softcore one and
    /// `approve_hardcore_downgrade` was not set. Nothing was stored.
    HardcoreDowngradeRefused,
}

impl PushOutcome {
    /// The snapshot this device now holds, if the push landed on the channel.
    pub fn snapshot(&self) -> Option<&Snapshot> {
        match self {
            Self::Created(s) | Self::Unchanged(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct MissingContent {
    #[serde(default)]
    missing: Vec<String>,
}

#[derive(Deserialize)]
struct SnapshotConflict {
    #[serde(default)]
    current: Option<Snapshot>,
    branch: Snapshot,
    #[serde(default = "unknown_reason", deserialize_with = "reason_or_unknown")]
    reason: ConflictReason,
}

fn unknown_reason() -> ConflictReason {
    ConflictReason::Unknown
}

fn reason_or_unknown<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<ConflictReason, D::Error> {
    Ok(crate::de::lenient_enum(d)?.unwrap_or(ConflictReason::Unknown))
}

/// Filters for a channel's history.
#[derive(Debug, Clone, Default)]
pub struct HistoryQuery {
    /// 1–100 (default 50).
    pub limit: Option<u32>,
    /// The id of the last snapshot on the previous page.
    pub cursor: Option<SnapshotId>,
    pub save_target: Option<String>,
    pub device_id: Option<DeviceId>,
}

impl SnapshotPush {
    /// A push of `manifest` with no content parts yet.
    pub fn new(manifest: SnapshotManifest) -> Self {
        Self {
            device_id: None,
            manifest,
            save: None,
            save_screenshot: None,
            states: BTreeMap::new(),
            state_screenshots: BTreeMap::new(),
            upload_eagerly: false,
        }
    }

    fn part_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        if self.save.is_some() {
            names.push("save".to_owned());
        }
        for (core, slot) in self.states.keys() {
            names.push(format!("state:{core}:{slot}"));
        }
        names
    }

    async fn form(&self, include: &HashSet<String>) -> Result<(reqwest::multipart::Form, u64)> {
        let manifest = self.manifest.to_json().to_string();
        let mut len = manifest.len() as u64;
        let mut form = reqwest::multipart::Form::new()
            .percent_encode_noop()
            .text("manifest", manifest);
        if include.contains("save") {
            if let Some(save) = &self.save {
                let (part, l) = save.source.part(&save.file_name).await?;
                len += l;
                form = form.part("save", part);
            }
            if let Some(shot) = &self.save_screenshot {
                let (part, l) = shot.source.part(&shot.file_name).await?;
                len += l;
                form = form.part("save_screenshot", part);
            }
        }
        for ((core, slot), file) in &self.states {
            let name = format!("state:{core}:{slot}");
            if !include.contains(&name) {
                continue;
            }
            let (part, l) = file.source.part(&file.file_name).await?;
            len += l;
            form = form.part(name.clone(), part);
            if let Some(shot) = self.state_screenshots.get(&(core.clone(), slot.clone())) {
                let (part, l) = shot.source.part(&shot.file_name).await?;
                len += l;
                form = form.part(format!("{name}:screenshot"), part);
            }
        }
        Ok((form, len))
    }
}

impl RommClient {
    /// `GET /api/channels`: the caller's channels on the given ROM files
    /// (batched by [`CHANNEL_QUERY_BATCH`]), each with its current snapshot.
    /// There is no "all my channels" query. Listing for a device records the
    /// current snapshot it has now seen.
    pub async fn channels(&self, query: &ChannelQuery) -> Result<Vec<Channel>> {
        let mut out: Vec<Channel> = Vec::new();
        let mut seen = HashSet::new();
        let file_batches: Vec<&[FileId]> = if query.rom_file_ids.is_empty() {
            vec![&[]]
        } else {
            query.rom_file_ids.chunks(CHANNEL_QUERY_BATCH).collect()
        };
        for (n, files) in file_batches.into_iter().enumerate() {
            let mut q = Query::new();
            q.many("rom_file_id", files.iter().map(|f| f.0));
            if n == 0 {
                q.many("channel_id", query.channel_ids.iter());
                q.opt(
                    "detached_platform_id",
                    query.detached_platform_id.map(|p| p.0),
                );
            }
            if q.as_slice().is_empty() {
                continue;
            }
            q.opt("device_id", query.device_id.as_ref().map(|d| d.0.as_str()));
            let rb = self.get(self.api(&["channels"])).query(q.as_slice());
            let batch: Vec<Channel> = self.call_json(rb, "channels").await?;
            out.extend(batch.into_iter().filter(|c| seen.insert(c.id)));
        }
        Ok(out)
    }

    /// `POST /api/channels`: create an empty channel on a ROM file. Pass a
    /// client-chosen id ([`ChannelId::new_v7`]) so a channel created offline
    /// keeps its id; a taken id answers 409.
    pub async fn create_channel(
        &self,
        rom_file_id: FileId,
        label: &str,
        id: Option<ChannelId>,
    ) -> Result<Channel> {
        let mut body = json!({ "rom_file_id": rom_file_id, "label": label });
        if let Some(id) = id {
            body["id"] = json!(id);
        }
        let rb = self.post(self.api(&["channels"])).json(&body);
        self.call_json(rb, "channel").await
    }

    /// `POST /api/snapshots`: push a snapshot. Sends the manifest (and, with
    /// `upload_eagerly`, every part); on `400 {missing}` re-sends with only
    /// the missing parts. 201, 200 and 409 come back as [`PushOutcome`].
    pub async fn push_snapshot(&self, push: &SnapshotPush) -> Result<PushOutcome> {
        let mut include: HashSet<String> = if push.upload_eagerly {
            push.part_names().into_iter().collect()
        } else {
            HashSet::new()
        };
        let available: HashSet<String> = push.part_names().into_iter().collect();
        for attempt in 0..2 {
            let (form, len) = push.form(&include).await?;
            let mut q = Query::new();
            q.opt("device_id", push.device_id.as_ref().map(|d| d.0.as_str()));
            let rb = self
                .post(self.api(&["snapshots"]))
                .timeout(self.upload_timeout(len))
                .query(q.as_slice())
                .multipart(form);
            let raw = self.call_raw(rb).await?;
            match raw.status.as_u16() {
                200 => return Ok(PushOutcome::Unchanged(raw.into_json("snapshot")?)),
                201 => return Ok(PushOutcome::Created(raw.into_json("snapshot")?)),
                409 => {
                    let value = raw.json_value().unwrap_or_default();
                    if value.get("hardcore_downgrade").and_then(|v| v.as_bool()) == Some(true) {
                        return Ok(PushOutcome::HardcoreDowngradeRefused);
                    }
                    if value.get("branch").is_some() {
                        let conflict: SnapshotConflict = serde_json::from_value(value)
                            .map_err(|e| RommError::decode("snapshot conflict", e))?;
                        return Ok(PushOutcome::Branched {
                            current: conflict.current.map(Box::new),
                            branch: Box::new(conflict.branch),
                            reason: conflict.reason,
                        });
                    }
                    return Err(raw.error());
                }
                400 => {
                    let missing = raw
                        .json_value()
                        .and_then(|v| serde_json::from_value::<MissingContent>(v).ok())
                        .map(|m| m.missing)
                        .unwrap_or_default();
                    if missing.is_empty() || attempt == 1 {
                        return Err(raw.error());
                    }
                    let unknown: Vec<&String> =
                        missing.iter().filter(|m| !available.contains(*m)).collect();
                    if !unknown.is_empty() {
                        return Err(RommError::InvalidInput(format!(
                            "the server needs parts that were not supplied: {unknown:?}"
                        )));
                    }
                    tracing::debug!(parts = ?missing, "snapshot push: sending missing content");
                    include = missing.into_iter().collect();
                }
                _ => return Err(raw.error()),
            }
        }
        Err(RommError::InvalidInput(
            "snapshot push did not settle".into(),
        ))
    }

    /// `GET /api/snapshots/{id}`. With `hold`, records that the device now
    /// holds this snapshot: call it after applying a downloaded snapshot.
    pub async fn snapshot(
        &self,
        id: SnapshotId,
        hold: bool,
        device_id: Option<&DeviceId>,
    ) -> Result<Snapshot> {
        let mut q = Query::new();
        if hold {
            q.flag("hold", true);
        }
        q.opt("device_id", device_id.map(|d| d.0.as_str()));
        let rb = self
            .get(self.api(&["snapshots", &id.to_string()]))
            .query(q.as_slice());
        self.call_json(rb, "snapshot").await
    }

    /// `GET /api/snapshots?channel_id=…`: a channel's history, newest first,
    /// cursor-paginated.
    pub async fn snapshot_history(
        &self,
        channel_id: ChannelId,
        query: &HistoryQuery,
    ) -> Result<Vec<Snapshot>> {
        let mut q = Query::new();
        q.push("channel_id", channel_id);
        q.opt("limit", query.limit.map(|l| l.clamp(1, 100)));
        q.opt("cursor", query.cursor.map(|c| c.0));
        q.opt("save_target", query.save_target.as_deref());
        q.opt("device_id", query.device_id.as_ref().map(|d| d.0.as_str()));
        let rb = self.get(self.api(&["snapshots"])).query(q.as_slice());
        self.call_json(rb, "snapshot history").await
    }

    /// `PATCH /api/snapshots/{id}`: pin (any reader) or unpin a snapshot, so
    /// retention keeps it.
    pub async fn set_snapshot_pinned(&self, id: SnapshotId, pinned: bool) -> Result<Snapshot> {
        let rb = self
            .request(
                reqwest::Method::PATCH,
                self.api(&["snapshots", &id.to_string()]),
            )
            .timeout(self.config().request_timeout)
            .json(&json!({ "is_pinned": pinned }));
        self.call_json(rb, "snapshot").await
    }

    /// `DELETE /api/channels/{id}`: delete a channel (owner only). Its
    /// current and pinned snapshots are kept as archival.
    pub async fn delete_channel(&self, id: ChannelId) -> Result<()> {
        let rb = self.delete(self.api(&["channels", &id.to_string()]));
        self.call_empty(rb).await
    }

    /// `DELETE /api/channels/{id}/held`: forget what this device holds.
    pub async fn forget_held_snapshot(
        &self,
        channel_id: ChannelId,
        device_id: Option<&DeviceId>,
    ) -> Result<()> {
        let mut q = Query::new();
        q.opt("device_id", device_id.map(|d| d.0.as_str()));
        let rb = self
            .delete(self.api(&["channels", &channel_id.to_string(), "held"]))
            .query(q.as_slice());
        self.call_empty(rb).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_json_distinguishes_omitted_and_null() {
        let mut m = SnapshotManifest::new(FileId(5));
        m.label = Some("default".into());
        let v = m.to_json();
        assert!(v.get("expected_current_id").is_none());
        assert!(v.get("save").is_none());
        assert_eq!(v["rom_file_id"], 5);

        m.expected_current_id = Tri::Null;
        m.save = ManifestSave::Hash {
            hash: "0123456789abcdef0123456789abcdef".into(),
            shape: SaveShape::Single,
            format: SaveFormat::Native,
        };
        m.states
            .entry("snes9x".into())
            .or_default()
            .insert("1".into(), "f".repeat(32));
        let v = m.to_json();
        assert!(v["expected_current_id"].is_null());
        assert_eq!(v["save"]["shape"], "SINGLE");
        assert_eq!(v["save"]["format"], "native");
        assert_eq!(v["states"]["snes9x"]["1"], "f".repeat(32));

        m.expected_current_id = Tri::Value(SnapshotId(41));
        m.save = ManifestSave::None;
        let v = m.to_json();
        assert_eq!(v["expected_current_id"], 41);
        assert!(v["save"].is_null());
    }
}
