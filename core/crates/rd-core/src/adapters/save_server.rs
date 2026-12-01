//! [`RommSaveServer`]: the RomM HTTP client (`rd-romm`) as the sync engine's
//! [`SaveServer`] (`rd-sync` does no HTTP itself).
//!
//! Rules from the two crates' authors:
//! - Transport errors and timeouts are [`ServerError::Offline`] (as are 502,
//!   503 and 504 from a reverse proxy in front of a stopped RomM); 401 is
//!   [`ServerError::Unauthorized`]; a 409 on an upload is
//!   [`ServerError::Conflict`].
//! - `autocleanup_limit: Some(n)` sends `autocleanup=true&autocleanup_limit=n`;
//!   downloads always send `optimistic=false`.
//! - [`ServerCapabilities::snapshots`] comes from `ServerInfo::save_sync_v2`.
//! - Snapshot pushes: 201 → `Created`, 200 → `Unchanged`, 400 `missing` →
//!   `Missing`, 409 branched → `Branched`, 409 hardcore → `HardcoreDowngrade`.
//! - `ExpectedCurrent` is omit / `null` / id, which `rd_romm::Tri` expresses.
//! - Snapshot saves download through `/api/saves/{id}/content`.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use rd_model::{DeviceId, FileId, GameId};
use rd_romm::{
    ChannelId, ChannelQuery, RommClient, RommError, SaveDownloadOptions, SaveId, SaveQuery,
    SaveUpload, SnapshotId, SnapshotPush, StateId, StateQuery, StateUpload, SyncComplete,
    SyncSessionId, Tri, UploadFile,
};
use rd_sync::server::{
    BoxFuture, Channel, ClientSave, CompleteSession, DeviceSyncInfo, ExpectedCurrent, IngestResult,
    IngestStatus, NegotiateAction, NegotiateRequest, NegotiateResponse, PlaySessionEntry,
    PlaySessionIngest, PushOutcome, SaveServer, ServerCapabilities, ServerError, ServerResult,
    ServerSave, ServerStateFile, Snapshot, SnapshotKind, SnapshotManifest, SnapshotPart,
    SnapshotSave, SnapshotStateRef, SyncOperation, UploadSave, UploadState,
};

/// The sync engine's view of a RomM server, over [`RommClient`].
#[derive(Debug, Clone)]
pub struct RommSaveServer {
    client: RommClient,
}

impl RommSaveServer {
    pub fn new(client: RommClient) -> Self {
        Self { client }
    }
}

/// Map an `rd-romm` error to the engine's error.
pub fn map_error(e: RommError) -> ServerError {
    match e {
        RommError::Timeout | RommError::Network(_) | RommError::Tls { .. } => {
            ServerError::Offline(e.to_string())
        }
        RommError::Server {
            status: 502..=504, ..
        } => ServerError::Offline(e.to_string()),
        RommError::Unauthorized => ServerError::Unauthorized,
        RommError::NotFound { detail } => {
            ServerError::NotFound(detail.unwrap_or_else(|| "not found".into()))
        }
        RommError::Conflict { detail, body } => ServerError::Conflict(
            detail
                .or_else(|| body.map(|b| b.to_string()))
                .unwrap_or_else(|| "conflict".into()),
        ),
        RommError::Decode { .. } | RommError::NotRomm => ServerError::Protocol(e.to_string()),
        other => match other.status() {
            Some(status) => ServerError::Http {
                status,
                message: other.to_string(),
            },
            None => ServerError::Protocol(other.to_string()),
        },
    }
}

fn epoch() -> DateTime<Utc> {
    DateTime::<Utc>::UNIX_EPOCH
}

fn size(n: i64) -> u64 {
    n.max(0) as u64
}

fn save_from(s: rd_romm::Save, rom: GameId) -> ServerSave {
    ServerSave {
        id: s.id.0,
        rom_id: s.rom_id.unwrap_or(rom),
        file_name: s.file_name,
        slot: s.slot,
        emulator: s.emulator,
        content_hash: s.content_hash,
        file_size_bytes: size(s.file_size_bytes),
        updated_at: s.updated_at.or(s.created_at).unwrap_or_else(epoch),
        origin_device_id: s.origin_device_id,
        device_syncs: s
            .device_syncs
            .into_iter()
            .map(|d| DeviceSyncInfo {
                device_id: d.device_id,
                device_name: d.device_name,
                last_synced_at: d.last_synced_at.unwrap_or_else(epoch),
                is_current: d.is_current,
            })
            .collect(),
    }
}

fn state_from(s: rd_romm::State, rom: GameId) -> ServerStateFile {
    ServerStateFile {
        id: s.id.0,
        rom_id: s.rom_id.unwrap_or(rom),
        file_name: s.file_name,
        emulator: s.emulator,
        core: s.core,
        content_hash: s.content_hash,
        file_size_bytes: size(s.file_size_bytes),
        updated_at: s.updated_at.or(s.created_at).unwrap_or_else(epoch),
        origin_device_id: s.origin_device_id,
    }
}

fn ingest_from(i: rd_romm::play::PlaySessionIngest) -> PlaySessionIngest {
    PlaySessionIngest {
        results: i
            .results
            .into_iter()
            .map(|r| IngestResult {
                index: r.index,
                status: match r.status.as_str() {
                    "created" => IngestStatus::Created,
                    "duplicate" | "skipped" => IngestStatus::Skipped,
                    _ => IngestStatus::Error,
                },
                id: r.id.map(|id| id.0),
                detail: r.detail,
            })
            .collect(),
        created_count: i.created_count.max(0) as u32,
        skipped_count: i.skipped_count.max(0) as u32,
    }
}

fn play_entry(e: &PlaySessionEntry) -> rd_romm::PlaySessionEntry {
    rd_romm::PlaySessionEntry {
        rom_id: Some(e.rom_id),
        save_slot: e.save_slot.clone(),
        start_time: e.start_time,
        end_time: e.end_time,
        duration_ms: e.duration_ms,
    }
}

fn snapshot_from(s: rd_romm::Snapshot) -> Snapshot {
    Snapshot {
        id: s.id.0,
        kind: match s.kind {
            rd_romm::SnapshotKind::Channel => SnapshotKind::Channel,
            rd_romm::SnapshotKind::Branch => SnapshotKind::Branch,
            // Archival, and kinds this build does not know: never a channel's head.
            _ => SnapshotKind::Archival,
        },
        channel_id: s.channel_id.map(|c| c.to_string()),
        parent_snapshot_id: s.parent_snapshot_id.map(|p| p.0),
        device_id: s.device.as_ref().and_then(|d| d.id.clone()),
        device_name: s.device.as_ref().and_then(|d| d.name.clone()),
        is_hardcore: s.is_hardcore,
        created_at: s.created_at.unwrap_or_else(epoch),
        save: s.save.map(|v| SnapshotSave {
            id: v.id.0,
            content_hash: v.content_hash.unwrap_or_default(),
            identity_hash: v.identity_hash,
            shape: v.shape.map(|sh| {
                match sh {
                    rd_romm::SaveShape::Single => "SINGLE",
                    rd_romm::SaveShape::Multi => "MULTI",
                    rd_romm::SaveShape::Folder => "FOLDER",
                }
                .to_owned()
            }),
            file_size_bytes: size(v.file_size_bytes),
        }),
        states: s
            .states
            .into_iter()
            .map(|(core, slots)| {
                let slots = slots
                    .into_iter()
                    .map(|(slot, st)| {
                        (
                            slot,
                            SnapshotStateRef {
                                id: st.id.0,
                                content_hash: st.content_hash.unwrap_or_default(),
                                file_size_bytes: size(st.file_size_bytes),
                            },
                        )
                    })
                    .collect::<BTreeMap<_, _>>();
                (core, slots)
            })
            .collect(),
    }
}

fn channel_from(c: rd_romm::Channel) -> Option<Channel> {
    // A detached channel (its ROM was removed) belongs to no file we sync.
    let rom_file_id = c.rom_file_id?.0;
    Some(Channel {
        id: c.id.to_string(),
        label: c.label,
        rom_file_id,
        is_hardcore: c.is_hardcore,
        current_snapshot_id: c.current_snapshot_id.map(|s| s.0),
        current: c.current.map(snapshot_from),
    })
}

fn channel_id(s: &str) -> ServerResult<ChannelId> {
    uuid::Uuid::parse_str(s)
        .map(ChannelId)
        .map_err(|e| ServerError::Protocol(format!("channel id {s:?} is not a UUID: {e}")))
}

fn manifest_to(m: &SnapshotManifest) -> ServerResult<rd_romm::SnapshotManifest> {
    let save = match &m.save {
        None => rd_romm::ManifestSave::None,
        Some(s) => rd_romm::ManifestSave::Hash {
            hash: s.hash.clone(),
            shape: match s.shape.as_str() {
                "MULTI" => rd_romm::SaveShape::Multi,
                "FOLDER" => rd_romm::SaveShape::Folder,
                _ => rd_romm::SaveShape::Single,
            },
            format: if s.format == "neutral" {
                rd_romm::SaveFormat::Neutral
            } else {
                rd_romm::SaveFormat::Native
            },
        },
    };
    let mut out = rd_romm::SnapshotManifest::new(FileId(m.rom_file_id));
    out.channel_id = m.channel_id.as_deref().map(channel_id).transpose()?;
    out.label = m.label.clone();
    out.expected_current_id = match m.expected_current_id {
        ExpectedCurrent::Infer => Tri::Omit,
        ExpectedCurrent::Empty => Tri::Null,
        ExpectedCurrent::Id(id) => Tri::Value(SnapshotId(id)),
    };
    out.parent_snapshot_id = match m.parent_snapshot_id {
        Some(id) => Tri::Value(SnapshotId(id)),
        None => Tri::Omit,
    };
    out.save = save;
    out.states = m.states.clone();
    out.is_hardcore = m.is_hardcore;
    out.approve_hardcore_downgrade = m.approve_hardcore_downgrade;
    out.emulator = m.emulator.clone();
    out.core = m.core.clone();
    Ok(out)
}

/// The content parts a manifest refers to (what the server may ask for).
fn manifest_parts(m: &SnapshotManifest) -> Vec<String> {
    let mut parts = Vec::new();
    if m.save.is_some() {
        parts.push("save".to_owned());
    }
    for (core, slots) in &m.states {
        for slot in slots.keys() {
            parts.push(format!("state:{core}:{slot}"));
        }
    }
    parts
}

fn negotiate_to(req: NegotiateRequest) -> rd_romm::NegotiateRequest {
    rd_romm::NegotiateRequest {
        device_id: Some(DeviceId(req.device_id)),
        saves: req
            .saves
            .into_iter()
            .map(|s: ClientSave| rd_romm::ClientSave {
                rom_id: s.rom_id,
                file_name: s.file_name,
                slot: Some(s.slot),
                emulator: Some(s.emulator),
                content_hash: Some(s.content_hash),
                updated_at: s.updated_at,
                file_size_bytes: s.file_size_bytes as i64,
            })
            .collect(),
        rom_ids: req.rom_ids,
        restore_unlisted: req.restore_unlisted,
        emulators: req.emulators,
        cores: None,
    }
}

fn negotiate_from(resp: rd_romm::NegotiateResponse) -> NegotiateResponse {
    NegotiateResponse {
        session_id: resp.session_id.0,
        operations: resp
            .operations
            .into_iter()
            .map(|o| SyncOperation {
                action: match o.action {
                    rd_romm::SyncAction::Upload => NegotiateAction::Upload,
                    rd_romm::SyncAction::Download => NegotiateAction::Download,
                    rd_romm::SyncAction::Conflict => NegotiateAction::Conflict,
                    rd_romm::SyncAction::Delete => NegotiateAction::Delete,
                    rd_romm::SyncAction::NoOp => NegotiateAction::NoOp,
                    // An action this build does not know carries no verdict:
                    // the engine's hash table decides (design 03 §3.19.5).
                    rd_romm::SyncAction::Unknown => {
                        tracing::warn!(reason = %o.reason, "unknown negotiate action; ignoring it");
                        NegotiateAction::NoOp
                    }
                },
                rom_id: o.rom_id,
                save_id: o.save_id.map(|s| s.0),
                file_name: o.file_name,
                slot: o.slot,
                emulator: o.emulator,
                reason: o.reason,
                server_updated_at: o.server_updated_at,
                server_content_hash: o.server_content_hash,
            })
            .collect(),
    }
}

impl SaveServer for RommSaveServer {
    fn capabilities(&self) -> ServerCapabilities {
        ServerCapabilities {
            snapshots: self
                .client
                .cached_server_info()
                .is_some_and(|i| i.save_sync_v2),
        }
    }

    fn negotiate(&self, req: NegotiateRequest) -> BoxFuture<'_, ServerResult<NegotiateResponse>> {
        Box::pin(async move {
            let resp = self
                .client
                .negotiate(&negotiate_to(req))
                .await
                .map_err(map_error)?;
            Ok(negotiate_from(resp))
        })
    }

    fn upload_save(&self, req: UploadSave) -> BoxFuture<'_, ServerResult<ServerSave>> {
        Box::pin(async move {
            let rom = req.rom_id;
            let mut up = SaveUpload::new(rom, UploadFile::new(req.file_name, req.bytes));
            up.slot = Some(req.slot);
            up.emulator = Some(req.emulator);
            up.device_id = Some(DeviceId(req.device_id));
            up.content_hash = Some(req.content_hash);
            up.session_id = req.session_id.map(SyncSessionId);
            up.overwrite = req.overwrite;
            if let Some(limit) = req.autocleanup_limit {
                up.autocleanup = true;
                up.autocleanup_limit = Some(limit);
            }
            let saved = self.client.upload_save(&up).await.map_err(map_error)?;
            Ok(save_from(saved, rom))
        })
    }

    fn download_save(
        &self,
        save_id: i64,
        device_id: String,
        session_id: Option<i64>,
    ) -> BoxFuture<'_, ServerResult<Vec<u8>>> {
        Box::pin(async move {
            let options = SaveDownloadOptions {
                device_id: Some(DeviceId(device_id)),
                session_id: session_id.map(SyncSessionId),
                optimistic: false,
            };
            let download = self
                .client
                .download_save(SaveId(save_id), &options)
                .await
                .map_err(map_error)?;
            let bytes = download.bytes().await.map_err(map_error)?;
            Ok(bytes.to_vec())
        })
    }

    fn ack_download(
        &self,
        save_id: i64,
        device_id: String,
        content_hash: String,
    ) -> BoxFuture<'_, ServerResult<()>> {
        Box::pin(async move {
            self.client
                .confirm_save_downloaded(SaveId(save_id), &DeviceId(device_id), Some(&content_hash))
                .await
                .map_err(map_error)?;
            Ok(())
        })
    }

    fn list_saves(
        &self,
        rom_id: GameId,
        device_id: String,
    ) -> BoxFuture<'_, ServerResult<Vec<ServerSave>>> {
        Box::pin(async move {
            let query = SaveQuery {
                rom_id: Some(rom_id),
                device_id: Some(DeviceId(device_id)),
                ..Default::default()
            };
            let saves = self.client.saves(&query).await.map_err(map_error)?;
            Ok(saves.into_iter().map(|s| save_from(s, rom_id)).collect())
        })
    }

    fn complete_session(
        &self,
        session_id: i64,
        body: CompleteSession,
    ) -> BoxFuture<'_, ServerResult<Option<PlaySessionIngest>>> {
        Box::pin(async move {
            let complete = SyncComplete {
                operations_completed: body.operations_completed,
                operations_failed: body.operations_failed,
                play_sessions: (!body.play_sessions.is_empty())
                    .then(|| body.play_sessions.iter().map(play_entry).collect()),
            };
            let resp = self
                .client
                .complete_sync_session(SyncSessionId(session_id), &complete)
                .await
                .map_err(map_error)?;
            Ok(resp.play_session_ingest.map(ingest_from))
        })
    }

    fn list_states(&self, rom_id: GameId) -> BoxFuture<'_, ServerResult<Vec<ServerStateFile>>> {
        Box::pin(async move {
            let query = StateQuery {
                rom_id: Some(rom_id),
                ..Default::default()
            };
            let states = self.client.states(&query).await.map_err(map_error)?;
            Ok(states.into_iter().map(|s| state_from(s, rom_id)).collect())
        })
    }

    fn upload_state(&self, req: UploadState) -> BoxFuture<'_, ServerResult<ServerStateFile>> {
        Box::pin(async move {
            let rom = req.rom_id;
            let up = StateUpload {
                rom_id: rom,
                file: UploadFile::new(req.file_name, req.bytes),
                screenshot: None,
                emulator: Some(req.emulator),
                emulator_version: None,
                core: req.core,
                core_version: None,
                device_id: Some(DeviceId(req.device_id)),
            };
            let state = self.client.upload_state(&up).await.map_err(map_error)?;
            Ok(state_from(state, rom))
        })
    }

    fn download_state(&self, state_id: i64) -> BoxFuture<'_, ServerResult<Vec<u8>>> {
        Box::pin(async move {
            let download = self
                .client
                .download_state(StateId(state_id))
                .await
                .map_err(map_error)?;
            Ok(download.bytes().await.map_err(map_error)?.to_vec())
        })
    }

    fn post_play_sessions(
        &self,
        device_id: String,
        sessions: Vec<PlaySessionEntry>,
    ) -> BoxFuture<'_, ServerResult<PlaySessionIngest>> {
        Box::pin(async move {
            let entries: Vec<_> = sessions.iter().map(play_entry).collect();
            let ingest = self
                .client
                .record_play_sessions(Some(&DeviceId(device_id)), &entries)
                .await
                .map_err(map_error)?;
            Ok(ingest_from(ingest))
        })
    }

    fn list_channels(
        &self,
        rom_file_ids: Vec<i64>,
        device_id: String,
    ) -> BoxFuture<'_, ServerResult<Vec<Channel>>> {
        Box::pin(async move {
            let query = ChannelQuery {
                rom_file_ids: rom_file_ids.into_iter().map(FileId).collect(),
                device_id: Some(DeviceId(device_id)),
                ..Default::default()
            };
            let channels = self.client.channels(&query).await.map_err(map_error)?;
            Ok(channels.into_iter().filter_map(channel_from).collect())
        })
    }

    fn create_channel(
        &self,
        rom_file_id: i64,
        label: String,
        id: String,
    ) -> BoxFuture<'_, ServerResult<Channel>> {
        Box::pin(async move {
            let id = channel_id(&id)?;
            let channel = self
                .client
                .create_channel(FileId(rom_file_id), &label, Some(id))
                .await
                .map_err(map_error)?;
            channel_from(channel)
                .ok_or_else(|| ServerError::Protocol("the new channel has no ROM file".into()))
        })
    }

    fn push_snapshot(
        &self,
        device_id: String,
        manifest: SnapshotManifest,
        parts: Vec<SnapshotPart>,
    ) -> BoxFuture<'_, ServerResult<PushOutcome>> {
        Box::pin(async move {
            let mut push = SnapshotPush::new(manifest_to(&manifest)?);
            push.device_id = Some(DeviceId(device_id));
            let supplied = !parts.is_empty();
            // rd-sync's parts carry no file name; the server only displays it.
            let save_name = match manifest.save.as_ref().map(|s| s.shape.as_str()) {
                Some("SINGLE") | None => "save.sav",
                Some(_) => "save.zip",
            };
            for part in parts {
                let name = part.name.clone();
                if name == "save" {
                    push.save = Some(UploadFile::new(save_name, part.bytes));
                } else if let Some(rest) = name.strip_prefix("state:")
                    && let Some((core, slot)) = rest.split_once(':')
                {
                    let file = UploadFile::new(format!("{core}.state{slot}"), part.bytes);
                    push.states.insert((core.to_owned(), slot.to_owned()), file);
                } else {
                    return Err(ServerError::Protocol(format!(
                        "unknown snapshot part {name}"
                    )));
                }
            }
            // The engine only sends parts after the server asked for them, so
            // they go with the first request.
            push.upload_eagerly = supplied;
            match self.client.push_snapshot(&push).await {
                Ok(rd_romm::PushOutcome::Created(s)) => Ok(PushOutcome::Created(snapshot_from(s))),
                Ok(rd_romm::PushOutcome::Unchanged(s)) => {
                    Ok(PushOutcome::Unchanged(snapshot_from(s)))
                }
                Ok(rd_romm::PushOutcome::Branched {
                    current, branch, ..
                }) => Ok(PushOutcome::Branched {
                    current: current.map(|c| snapshot_from(*c)),
                    branch: snapshot_from(*branch),
                }),
                Ok(rd_romm::PushOutcome::HardcoreDowngradeRefused) => {
                    Ok(PushOutcome::HardcoreDowngrade)
                }
                // rd-romm answers a `400 {missing}` for parts it was not given
                // with InvalidInput (it cannot send what it does not have).
                // Without parts, that is the server asking for content: report
                // the parts the manifest refers to, as the engine expects.
                Err(RommError::InvalidInput(msg)) if !supplied => {
                    tracing::debug!(%msg, "snapshot push: the server wants content");
                    Ok(PushOutcome::Missing(manifest_parts(&manifest)))
                }
                Err(e) => Err(map_error(e)),
            }
        })
    }

    fn get_snapshot(
        &self,
        id: i64,
        device_id: String,
        hold: bool,
    ) -> BoxFuture<'_, ServerResult<Snapshot>> {
        Box::pin(async move {
            let snap = self
                .client
                .snapshot(SnapshotId(id), hold, Some(&DeviceId(device_id)))
                .await
                .map_err(map_error)?;
            Ok(snapshot_from(snap))
        })
    }

    fn pin_snapshot(&self, id: i64, pinned: bool) -> BoxFuture<'_, ServerResult<()>> {
        Box::pin(async move {
            self.client
                .set_snapshot_pinned(SnapshotId(id), pinned)
                .await
                .map_err(map_error)?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
