//! An in-memory RomM for tests: [`FakeSaveServer`].
//!
//! It ports RomM **5.4.1**'s save semantics (docs/research/romm-api.md §5.2;
//! `backend/endpoints/saves.py`, `backend/endpoints/sync/__init__.py`,
//! `backend/handler/sync/comparison.py` at tag `5.4.1`):
//!
//! * Saves are paired on `(rom_id, slot)`; the newest row of a slot is its
//!   current version and older rows are history. Slotted uploads get a
//!   datetime-tagged file name.
//! * Per-device baselines (`DeviceSaveSync`): `last_synced_at`,
//!   `last_sync_hash`, `last_sync_server_hash`, recorded by uploads, by
//!   acknowledged downloads and by negotiate on identical content.
//! * The `overwrite=false` guard: an upload into a slot answers 409 when the
//!   device has no baseline on the slot's newest save, or its baseline is
//!   older than that save. Like 5.4.1, the guard looks at the whole slot, not
//!   the lineage (RomM master narrows it to the emulator and core).
//! * Content-hash dedup: uploading content the slot already holds (without
//!   `overwrite`) creates no row and promotes that version to head.
//! * Negotiate: equal hashes → `no_op` (baseline recorded); a client hash
//!   tombstoned before the client wrote it → `download` (or `delete` when the
//!   slot is gone); with a baseline, the three-way comparison; without one,
//!   timestamps; unlisted server saves → `download` unless the device synced
//!   them and they did not change since.
//! * Retention per lineage (50, or the client's `autocleanup_limit`), with
//!   pruned versions recorded as tombstones.
//!
//! RomM 5.5 channels and snapshots are modelled as far as the engine uses
//! them: client-chosen channel ids, compare-and-swap pushes with
//! `expected_current_id`, `400 missing` for content the channel lacks, 409
//! branches that keep the stale push, and `hold=true`.
//!
//! Fault injection: offline mode, latency, one-shot failures per operation,
//! and truncated or dropped downloads. Every call is logged.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Utc};
use rd_model::GameId;

use crate::clock::Clock;
use crate::hash;
use crate::server::*;

/// Server-side operations, for call logs and fault injection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FakeOp {
    Negotiate,
    UploadSave,
    DownloadSave,
    AckDownload,
    ListSaves,
    CompleteSession,
    ListStates,
    UploadState,
    DownloadState,
    PostPlaySessions,
    ListChannels,
    CreateChannel,
    PushSnapshot,
    GetSnapshot,
    PinSnapshot,
}

/// How the next download goes wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadFault {
    /// The body is cut short (the client sees bytes that do not match).
    Truncate,
    /// The connection drops mid-transfer.
    Disconnect,
}

/// A save row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeSave {
    pub id: i64,
    pub rom_id: GameId,
    pub slot: Option<String>,
    pub emulator: Option<String>,
    pub file_name: String,
    pub content_hash: String,
    pub bytes: Vec<u8>,
    pub updated_at: DateTime<Utc>,
    pub origin_device: Option<String>,
    /// Held by a 5.5 snapshot of this channel.
    pub channel_id: Option<String>,
}

impl FakeSave {
    fn ext(&self) -> String {
        self.file_name
            .rsplit_once('.')
            .map(|(_, e)| e.to_owned())
            .unwrap_or_default()
    }
}

/// `DeviceSaveSync`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Baseline {
    pub last_synced_at: DateTime<Utc>,
    pub last_sync_hash: Option<String>,
    pub last_sync_server_hash: Option<String>,
    pub is_untracked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeSyncSession {
    pub device_id: String,
    pub completed: bool,
    pub operations_completed: u32,
    pub operations_failed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakePlaySession {
    pub id: i64,
    pub device_id: String,
    pub entry: PlaySessionEntry,
}

#[derive(Debug, Clone)]
struct FakeState {
    id: i64,
    rom_id: GameId,
    file_name: String,
    emulator: String,
    core: Option<String>,
    bytes: Vec<u8>,
    updated_at: DateTime<Utc>,
    origin_device: String,
}

#[derive(Debug, Clone)]
struct FakeChannel {
    id: String,
    label: String,
    rom_file_id: i64,
    is_hardcore: bool,
    current: Option<i64>,
}

#[derive(Debug, Clone)]
struct FakeSnapshot {
    id: i64,
    kind: SnapshotKind,
    channel_id: String,
    parent: Option<i64>,
    device: Option<String>,
    created_at: DateTime<Utc>,
    save_id: Option<i64>,
    is_hardcore: bool,
    pinned: bool,
}

/// Versions a slot lost: (content hash, when it was removed).
type Tombstones = Vec<(String, DateTime<Utc>)>;

#[derive(Default)]
struct Inner {
    snapshots: bool,
    offline: bool,
    latency: Duration,
    next_id: i64,
    devices: BTreeMap<String, String>,
    saves: Vec<FakeSave>,
    syncs: HashMap<(String, i64), Baseline>,
    tombstones: HashMap<(GameId, String), Tombstones>,
    sessions: BTreeMap<i64, FakeSyncSession>,
    play_sessions: Vec<FakePlaySession>,
    states: Vec<FakeState>,
    channels: Vec<FakeChannel>,
    snapshot_rows: Vec<FakeSnapshot>,
    held: HashMap<(String, String), i64>,
    failures: VecDeque<(FakeOp, ServerError)>,
    download_faults: VecDeque<DownloadFault>,
    calls: Vec<FakeOp>,
}

impl Inner {
    fn id(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }
}

/// RomM's cap on versions per slot lineage.
pub const MAX_SAVES_PER_SLOT: usize = 50;
/// Tombstones remembered per slot.
const MAX_REMEMBERED_HASHES: usize = 100;

/// The in-memory RomM. Share one between simulated devices with `Arc`.
pub struct FakeSaveServer {
    clock: Arc<dyn Clock>,
    inner: Mutex<Inner>,
}

impl std::fmt::Debug for FakeSaveServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeSaveServer").finish_non_exhaustive()
    }
}

impl FakeSaveServer {
    /// A RomM 5.4 server.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            inner: Mutex::new(Inner::default()),
        }
    }

    /// A RomM 5.5 server (reports `SAVE_SYNC`).
    pub fn new_v55(clock: Arc<dyn Clock>) -> Self {
        let s = Self::new(clock);
        s.lock().snapshots = true;
        s
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().expect("fake server lock")
    }

    fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    // ------------------------------------------------------------ test controls

    /// Register a device (pairing).
    pub fn add_device(&self, id: &str, name: &str) {
        self.lock().devices.insert(id.into(), name.into());
    }

    /// Every call fails with [`ServerError::Offline`] while set.
    pub fn set_offline(&self, offline: bool) {
        self.lock().offline = offline;
    }

    /// Delay every call (to exercise time budgets).
    pub fn set_latency(&self, latency: Duration) {
        self.lock().latency = latency;
    }

    /// The next call of `op` fails with `err`.
    pub fn fail_next(&self, op: FakeOp, err: ServerError) {
        self.lock().failures.push_back((op, err));
    }

    /// The next download goes wrong this way.
    pub fn fault_next_download(&self, fault: DownloadFault) {
        self.lock().download_faults.push_back(fault);
    }

    pub fn calls(&self) -> Vec<FakeOp> {
        self.lock().calls.clone()
    }

    pub fn clear_calls(&self) {
        self.lock().calls.clear();
    }

    /// Every version of a slot, newest first.
    pub fn slot_versions(&self, rom_id: GameId, slot: &str) -> Vec<FakeSave> {
        let s = self.lock();
        let mut v: Vec<FakeSave> = s
            .saves
            .iter()
            .filter(|x| x.rom_id == rom_id && x.slot.as_deref() == Some(slot))
            .cloned()
            .collect();
        v.sort_by_key(|x| std::cmp::Reverse((x.updated_at, x.id)));
        v
    }

    /// The current version of a slot.
    pub fn slot_head(&self, rom_id: GameId, slot: &str) -> Option<FakeSave> {
        self.slot_versions(rom_id, slot).into_iter().next()
    }

    /// Delete a save as a user would on the web UI (records a tombstone).
    pub fn delete_save(&self, id: i64) {
        let now = self.now();
        let mut s = self.lock();
        if let Some(pos) = s.saves.iter().position(|x| x.id == id) {
            let save = s.saves.remove(pos);
            if let Some(slot) = save.slot.clone() {
                remember_removed(&mut s, save.rom_id, &slot, &save.content_hash, now);
            }
            s.syncs.retain(|(_, sid), _| *sid != id);
        }
    }

    pub fn baseline(&self, device_id: &str, save_id: i64) -> Option<Baseline> {
        self.lock()
            .syncs
            .get(&(device_id.to_owned(), save_id))
            .cloned()
    }

    pub fn play_sessions(&self) -> Vec<FakePlaySession> {
        self.lock().play_sessions.clone()
    }

    pub fn sync_sessions(&self) -> Vec<(i64, FakeSyncSession)> {
        self.lock()
            .sessions
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect()
    }

    /// The bytes of a save row.
    pub fn save_bytes(&self, id: i64) -> Option<Vec<u8>> {
        self.lock()
            .saves
            .iter()
            .find(|x| x.id == id)
            .map(|x| x.bytes.clone())
    }

    /// 5.5: the channels of a ROM file.
    pub fn channels_of(&self, rom_file_id: i64) -> Vec<Channel> {
        let s = self.lock();
        s.channels
            .iter()
            .filter(|c| c.rom_file_id == rom_file_id)
            .map(|c| channel_view(&s, c))
            .collect()
    }

    /// 5.5: every snapshot of a channel, oldest first.
    pub fn snapshots_of(&self, channel_id: &str) -> Vec<Snapshot> {
        let s = self.lock();
        s.snapshot_rows
            .iter()
            .filter(|x| x.channel_id == channel_id)
            .map(|x| snapshot_view(&s, x))
            .collect()
    }

    /// 5.5: whether a snapshot is pinned.
    pub fn snapshot_pinned(&self, id: i64) -> bool {
        self.lock()
            .snapshot_rows
            .iter()
            .any(|x| x.id == id && x.pinned)
    }

    /// Latency, offline mode and injected failures; logs the call.
    async fn enter(&self, op: FakeOp) -> ServerResult<()> {
        let latency = {
            let mut s = self.lock();
            s.calls.push(op);
            if s.offline {
                return Err(ServerError::Offline("fake server is offline".into()));
            }
            if let Some(pos) = s.failures.iter().position(|(o, _)| *o == op) {
                let (_, err) = s.failures.remove(pos).expect("present");
                return Err(err);
            }
            s.latency
        };
        if !latency.is_zero() {
            tokio::time::sleep(latency).await;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- comparison

/// A port of `compare_save_state` (`backend/handler/sync/comparison.py`, 5.4.1).
#[allow(clippy::too_many_arguments)]
pub fn compare_save_state(
    client_hash: Option<&str>,
    client_updated_at: DateTime<Utc>,
    server_hash: Option<&str>,
    server_updated_at: DateTime<Utc>,
    device_last_synced_at: Option<DateTime<Utc>>,
    device_last_sync_hash: Option<&str>,
    device_last_sync_server_hash: Option<&str>,
    removed_at: &HashMap<String, DateTime<Utc>>,
) -> (NegotiateAction, &'static str) {
    use NegotiateAction::*;
    if let (Some(c), Some(s)) = (client_hash, server_hash)
        && !c.is_empty()
        && c == s
    {
        return (NoOp, "Content is identical");
    }
    if held_since_removal(client_hash, client_updated_at, removed_at) {
        return (Download, "Client holds a version removed on the server");
    }
    if let Some(synced) = device_last_synced_at {
        let client_unchanged =
            matches!((client_hash, device_last_sync_hash), (Some(c), Some(b)) if c == b);
        let server_unchanged =
            matches!((server_hash, device_last_sync_server_hash), (Some(s), Some(b)) if s == b);
        let client_changed = client_updated_at > synced && !client_unchanged;
        let server_changed = server_updated_at > synced && !server_unchanged;
        return match (client_changed, server_changed) {
            (true, true) => (Conflict, "Both sides changed since last sync"),
            (true, false) => (Upload, "Client save is newer than last sync"),
            (false, true) => (Download, "Server save is newer than last sync"),
            (false, false) => (NoOp, "No changes since last sync"),
        };
    }
    if client_updated_at > server_updated_at {
        return (Upload, "Client save is newer (no sync history)");
    }
    if server_updated_at > client_updated_at {
        return (Download, "Server save is newer (no sync history)");
    }
    if client_hash != server_hash {
        return (Conflict, "Same timestamp but different content");
    }
    (NoOp, "Saves appear identical")
}

fn held_since_removal(
    client_hash: Option<&str>,
    client_ts: DateTime<Utc>,
    removed_at: &HashMap<String, DateTime<Utc>>,
) -> bool {
    client_hash
        .and_then(|h| removed_at.get(h))
        .is_some_and(|removed| client_ts <= *removed)
}

fn remember_removed(s: &mut Inner, rom_id: GameId, slot: &str, hash: &str, at: DateTime<Utc>) {
    let list = s.tombstones.entry((rom_id, slot.to_owned())).or_default();
    list.retain(|(h, _)| h != hash);
    list.push((hash.to_owned(), at));
    if list.len() > MAX_REMEMBERED_HASHES {
        let excess = list.len() - MAX_REMEMBERED_HASHES;
        list.drain(..excess);
    }
}

fn record_sync(
    s: &mut Inner,
    device: &str,
    save_id: i64,
    synced_at: DateTime<Utc>,
    client: Option<String>,
    server: Option<String>,
) {
    s.syncs.insert(
        (device.to_owned(), save_id),
        Baseline {
            last_synced_at: synced_at,
            last_sync_hash: client,
            last_sync_server_hash: server,
            is_untracked: false,
        },
    );
}

fn save_view(s: &Inner, save: &FakeSave, device: Option<&str>) -> ServerSave {
    let mut device_syncs: Vec<DeviceSyncInfo> = s
        .syncs
        .iter()
        .filter(|((_, sid), _)| *sid == save.id)
        .map(|((dev, _), b)| DeviceSyncInfo {
            device_id: dev.clone(),
            device_name: s.devices.get(dev).cloned(),
            last_synced_at: b.last_synced_at,
            is_current: b.last_synced_at >= save.updated_at,
        })
        .collect();
    device_syncs.sort_by_key(|d| (Some(d.device_id.as_str()) != device, d.device_id.clone()));
    ServerSave {
        id: save.id,
        rom_id: save.rom_id,
        file_name: save.file_name.clone(),
        slot: save.slot.clone(),
        emulator: save.emulator.clone(),
        content_hash: Some(save.content_hash.clone()),
        file_size_bytes: save.bytes.len() as u64,
        updated_at: save.updated_at,
        origin_device_id: save.origin_device.clone(),
        device_syncs,
    }
}

fn tagged_name(file_name: &str, now: DateTime<Utc>) -> String {
    let tag = now.format("%Y-%m-%d_%H-%M-%S-%3f");
    match file_name.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem} [{tag}].{ext}"),
        None => format!("{file_name} [{tag}]"),
    }
}

fn ingest(s: &mut Inner, device: &str, entries: &[PlaySessionEntry]) -> PlaySessionIngest {
    let mut out = PlaySessionIngest::default();
    for (index, e) in entries.iter().enumerate() {
        let start = crate::clock::whole_seconds(e.start_time);
        let dup = s.play_sessions.iter().any(|p| {
            p.device_id == device && p.entry.rom_id == e.rom_id && p.entry.start_time == start
        });
        if dup {
            out.skipped_count += 1;
            out.results.push(IngestResult {
                index,
                status: IngestStatus::Skipped,
                id: None,
                detail: Some("duplicate".into()),
            });
            continue;
        }
        let id = s.id();
        s.play_sessions.push(FakePlaySession {
            id,
            device_id: device.to_owned(),
            entry: PlaySessionEntry {
                start_time: start,
                end_time: crate::clock::whole_seconds(e.end_time),
                ..e.clone()
            },
        });
        out.created_count += 1;
        out.results.push(IngestResult {
            index,
            status: IngestStatus::Created,
            id: Some(id),
            detail: None,
        });
    }
    out
}

fn snapshot_view(s: &Inner, x: &FakeSnapshot) -> Snapshot {
    let save = x
        .save_id
        .and_then(|id| s.saves.iter().find(|v| v.id == id))
        .map(|v| SnapshotSave {
            id: v.id,
            content_hash: v.content_hash.clone(),
            identity_hash: Some(v.content_hash.clone()),
            shape: None,
            file_size_bytes: v.bytes.len() as u64,
        });
    Snapshot {
        id: x.id,
        kind: x.kind,
        channel_id: Some(x.channel_id.clone()),
        parent_snapshot_id: x.parent,
        device_id: x.device.clone(),
        device_name: x.device.as_ref().and_then(|d| s.devices.get(d).cloned()),
        is_hardcore: x.is_hardcore,
        created_at: x.created_at,
        save,
        states: BTreeMap::new(),
    }
}

fn channel_view(s: &Inner, c: &FakeChannel) -> Channel {
    Channel {
        id: c.id.clone(),
        label: c.label.clone(),
        rom_file_id: c.rom_file_id,
        is_hardcore: c.is_hardcore,
        current_snapshot_id: c.current,
        current: c
            .current
            .and_then(|id| s.snapshot_rows.iter().find(|x| x.id == id))
            .map(|x| snapshot_view(s, x)),
    }
}

impl FakeSaveServer {
    fn do_negotiate(&self, req: NegotiateRequest) -> ServerResult<NegotiateResponse> {
        let mut s = self.lock();
        let device = req.device_id.clone();
        if !s.devices.contains_key(&device) {
            return Err(ServerError::NotFound(format!("device {device}")));
        }
        let session_id = s.id();
        s.sessions.insert(
            session_id,
            FakeSyncSession {
                device_id: device.clone(),
                completed: false,
                operations_completed: 0,
                operations_failed: 0,
            },
        );
        let scope: Option<Vec<GameId>> = req.rom_ids.as_ref().map(|r| {
            let mut v = r.clone();
            v.extend(req.saves.iter().map(|c| c.rom_id));
            v
        });
        // The newest row per (rom, slot), among slotted saves in scope.
        let mut current: BTreeMap<(GameId, String), FakeSave> = BTreeMap::new();
        for save in s.saves.iter().filter(|x| x.channel_id.is_none()) {
            let Some(slot) = &save.slot else { continue };
            if let Some(scope) = &scope
                && !scope.contains(&save.rom_id)
            {
                continue;
            }
            if let Some(emus) = &req.emulators
                && !save.emulator.as_ref().is_some_and(|e| emus.contains(e))
            {
                continue;
            }
            let key = (save.rom_id, slot.clone());
            let newer = current
                .get(&key)
                .is_none_or(|c| (save.updated_at, save.id) > (c.updated_at, c.id));
            if newer {
                current.insert(key, save.clone());
            }
        }
        let mut ops = Vec::new();
        let mut matched = Vec::new();
        for client in &req.saves {
            let key = (client.rom_id, client.slot.clone());
            let removed_at: HashMap<String, DateTime<Utc>> = s
                .tombstones
                .get(&key)
                .map(|l| l.iter().cloned().collect())
                .unwrap_or_default();
            let Some(server_save) = current.get(&key) else {
                let (action, reason) = if held_since_removal(
                    Some(&client.content_hash),
                    client.updated_at,
                    &removed_at,
                ) {
                    (NegotiateAction::Delete, "Save was deleted on the server")
                } else {
                    (
                        NegotiateAction::Upload,
                        "Save exists on client but not on server",
                    )
                };
                ops.push(SyncOperation {
                    action,
                    rom_id: client.rom_id,
                    save_id: None,
                    file_name: client.file_name.clone(),
                    slot: Some(client.slot.clone()),
                    emulator: Some(client.emulator.clone()),
                    reason: reason.into(),
                    server_updated_at: None,
                    server_content_hash: None,
                });
                continue;
            };
            matched.push(server_save.id);
            let sync = s.syncs.get(&(device.clone(), server_save.id)).cloned();
            if sync.as_ref().is_some_and(|b| b.is_untracked) {
                ops.push(op_for(
                    server_save,
                    NegotiateAction::NoOp,
                    "Save is untracked on this device",
                ));
                continue;
            }
            let (action, reason) = compare_save_state(
                Some(&client.content_hash),
                client.updated_at,
                Some(&server_save.content_hash),
                server_save.updated_at,
                sync.as_ref().map(|b| b.last_synced_at),
                sync.as_ref().and_then(|b| b.last_sync_hash.as_deref()),
                sync.as_ref()
                    .and_then(|b| b.last_sync_server_hash.as_deref()),
                &removed_at,
            );
            if action == NegotiateAction::NoOp && client.content_hash == server_save.content_hash {
                // record_identical_content
                let already = sync.as_ref().is_some_and(|b| {
                    b.is_untracked
                        || (b.last_sync_hash.as_deref() == Some(&server_save.content_hash)
                            && b.last_sync_server_hash.as_deref()
                                == Some(&server_save.content_hash))
                });
                if !already {
                    let (id, at, h) = (
                        server_save.id,
                        server_save.updated_at,
                        server_save.content_hash.clone(),
                    );
                    record_sync(&mut s, &device, id, at, Some(h.clone()), Some(h));
                }
            }
            ops.push(op_for(server_save, action, reason));
        }
        for save in current.values() {
            if matched.contains(&save.id) {
                continue;
            }
            let sync = s.syncs.get(&(device.clone(), save.id));
            match sync {
                Some(b) if b.is_untracked => continue,
                Some(b) => {
                    if save.updated_at <= b.last_synced_at && !req.restore_unlisted {
                        continue;
                    }
                    ops.push(op_for(
                        save,
                        NegotiateAction::Download,
                        "Server save updated since last sync, not present on client",
                    ));
                }
                None => ops.push(op_for(
                    save,
                    NegotiateAction::Download,
                    "Save exists on server but not on client",
                )),
            }
        }
        Ok(NegotiateResponse {
            session_id,
            operations: ops,
        })
    }

    fn do_upload(&self, req: UploadSave) -> ServerResult<ServerSave> {
        let now = self.now();
        let mut s = self.lock();
        let device = req.device_id.clone();
        if !s.devices.contains_key(&device) {
            return Err(ServerError::NotFound(format!("device {device}")));
        }
        let slot = req.slot.clone();
        let keep = req
            .autocleanup_limit
            .map(|l| (l.max(1) as usize).min(MAX_SAVES_PER_SLOT))
            .unwrap_or(MAX_SAVES_PER_SLOT);
        let in_slot = |s: &Inner| -> Vec<FakeSave> {
            let mut v: Vec<FakeSave> = s
                .saves
                .iter()
                .filter(|x| {
                    x.rom_id == req.rom_id
                        && x.slot.as_deref() == Some(&slot)
                        && x.channel_id.is_none()
                })
                .cloned()
                .collect();
            v.sort_by_key(|x| std::cmp::Reverse((x.updated_at, x.id)));
            v
        };
        // The overwrite=false guard, slot-wide as in 5.4.1.
        if !req.overwrite
            && let Some(latest) = in_slot(&s).into_iter().next()
        {
            let stale = s
                .syncs
                .get(&(device.clone(), latest.id))
                .is_none_or(|b| b.last_synced_at < latest.updated_at);
            if stale {
                return Err(ServerError::Conflict(
                    "Slot has a newer save since your last sync".into(),
                ));
            }
        }
        let content_hash = hash::content_hash(&req.bytes);
        let ext = req
            .file_name
            .rsplit_once('.')
            .map(|(_, e)| e.to_owned())
            .unwrap_or_default();
        // Content-hash dedup: promote the existing version to slot head.
        if !req.overwrite
            && let Some(existing) = in_slot(&s)
                .into_iter()
                .find(|x| x.content_hash == content_hash)
        {
            let head = in_slot(&s).into_iter().next().expect("slot is not empty");
            let mut promoted = existing.clone();
            if head.id != existing.id {
                promoted.updated_at = now.max(head.updated_at + chrono::Duration::seconds(1));
                if let Some(row) = s.saves.iter_mut().find(|x| x.id == existing.id) {
                    row.updated_at = promoted.updated_at;
                }
            }
            prune(
                &mut s,
                req.rom_id,
                &slot,
                existing.emulator.as_deref(),
                &ext,
                keep,
                now,
            );
            if s.saves.iter().any(|x| x.id == promoted.id) {
                record_sync(
                    &mut s,
                    &device,
                    promoted.id,
                    promoted.updated_at,
                    Some(req.content_hash.clone()),
                    Some(promoted.content_hash.clone()),
                );
            }
            return Ok(save_view(&s, &promoted, Some(&device)));
        }
        let id = s.id();
        let save = FakeSave {
            id,
            rom_id: req.rom_id,
            slot: Some(slot.clone()),
            emulator: Some(req.emulator.clone()),
            file_name: tagged_name(&req.file_name, now),
            content_hash,
            bytes: req.bytes,
            updated_at: now,
            origin_device: Some(device.clone()),
            channel_id: None,
        };
        s.saves.push(save.clone());
        record_sync(
            &mut s,
            &device,
            id,
            save.updated_at,
            Some(req.content_hash.clone()),
            Some(save.content_hash.clone()),
        );
        if let Some(sid) = req.session_id
            && let Some(sess) = s.sessions.get_mut(&sid)
        {
            sess.operations_completed += 1;
        }
        prune(
            &mut s,
            req.rom_id,
            &slot,
            Some(&req.emulator),
            &ext,
            keep,
            now,
        );
        Ok(save_view(&s, &save, Some(&device)))
    }

    fn do_ack(&self, save_id: i64, device: String, content_hash: String) -> ServerResult<()> {
        let mut s = self.lock();
        let save = s
            .saves
            .iter()
            .find(|x| x.id == save_id)
            .cloned()
            .ok_or_else(|| ServerError::NotFound(format!("save {save_id}")))?;
        if !s.devices.contains_key(&device) {
            return Err(ServerError::NotFound(format!("device {device}")));
        }
        let mut synced_at = save.updated_at;
        let mut server_hash = Some(save.content_hash.clone());
        let mut client_hash = Some(content_hash);
        let served = s.syncs.get(&(device.clone(), save_id)).cloned();
        if let Some(b) =
            served.filter(|b| b.last_sync_server_hash.is_some() && b.last_sync_hash.is_none())
        {
            synced_at = b.last_synced_at;
            server_hash = b.last_sync_server_hash;
        } else if client_hash != server_hash {
            client_hash = None;
            server_hash = None;
        }
        record_sync(
            &mut s,
            &device,
            save_id,
            synced_at,
            client_hash,
            server_hash,
        );
        Ok(())
    }

    fn do_push(
        &self,
        device: String,
        m: SnapshotManifest,
        parts: Vec<SnapshotPart>,
    ) -> ServerResult<PushOutcome> {
        let now = self.now();
        let mut s = self.lock();
        if !s.devices.contains_key(&device) {
            return Err(ServerError::NotFound(format!("device {device}")));
        }
        let label = m.label.clone().unwrap_or_else(|| "default".into());
        let ch_idx = match &m.channel_id {
            Some(id) => s.channels.iter().position(|c| &c.id == id),
            None => s
                .channels
                .iter()
                .position(|c| c.rom_file_id == m.rom_file_id && c.label == label),
        };
        let ch_idx = match ch_idx {
            Some(i) => i,
            None => {
                let id = m
                    .channel_id
                    .clone()
                    .unwrap_or_else(|| uuid::Uuid::now_v7().to_string());
                s.channels.push(FakeChannel {
                    id,
                    label,
                    rom_file_id: m.rom_file_id,
                    is_hardcore: m.is_hardcore,
                    current: None,
                });
                s.channels.len() - 1
            }
        };
        let channel = s.channels[ch_idx].clone();
        if channel.rom_file_id != m.rom_file_id {
            return Err(ServerError::Http {
                status: 422,
                message: "rom_file_id does not match the channel".into(),
            });
        }
        // Content: dedup by hash inside the channel, else the part must come.
        let mut save_id = None;
        if let Some(ms) = &m.save {
            let existing = s
                .saves
                .iter()
                .find(|x| x.channel_id.as_deref() == Some(&channel.id) && x.content_hash == ms.hash)
                .map(|x| x.id);
            save_id = match existing {
                Some(id) => Some(id),
                None => {
                    let Some(part) = parts.iter().find(|p| p.name == "save") else {
                        return Ok(PushOutcome::Missing(vec!["save".into()]));
                    };
                    if hash::content_hash(&part.bytes) != ms.hash {
                        return Err(ServerError::Http {
                            status: 422,
                            message: "save part does not match its hash".into(),
                        });
                    }
                    let id = s.id();
                    s.saves.push(FakeSave {
                        id,
                        rom_id: GameId(0),
                        slot: None,
                        emulator: m.emulator.clone(),
                        file_name: format!(
                            "snapshot-{id}.{}",
                            if ms.shape == "SINGLE" { "sav" } else { "zip" }
                        ),
                        content_hash: ms.hash.clone(),
                        bytes: part.bytes.clone(),
                        updated_at: now,
                        origin_device: Some(device.clone()),
                        channel_id: Some(channel.id.clone()),
                    });
                    Some(id)
                }
            };
        }
        let expected = match m.expected_current_id {
            ExpectedCurrent::Infer => s
                .held
                .get(&(device.clone(), channel.id.clone()))
                .copied()
                .or(channel.current),
            ExpectedCurrent::Empty => None,
            ExpectedCurrent::Id(i) => Some(i),
        };
        let current_hash = channel
            .current
            .and_then(|c| s.snapshot_rows.iter().find(|x| x.id == c))
            .and_then(|x| x.save_id)
            .and_then(|id| s.saves.iter().find(|v| v.id == id))
            .map(|v| v.content_hash.clone());
        if expected == channel.current {
            if let (Some(cur), Some(h)) = (channel.current, &current_hash)
                && m.save.as_ref().is_some_and(|ms| &ms.hash == h)
            {
                s.held.insert((device.clone(), channel.id.clone()), cur);
                let row = s
                    .snapshot_rows
                    .iter()
                    .find(|x| x.id == cur)
                    .cloned()
                    .expect("current exists");
                return Ok(PushOutcome::Unchanged(snapshot_view(&s, &row)));
            }
            let id = s.id();
            let row = FakeSnapshot {
                id,
                kind: SnapshotKind::Channel,
                channel_id: channel.id.clone(),
                parent: m.parent_snapshot_id.or(channel.current),
                device: Some(device.clone()),
                created_at: now,
                save_id,
                is_hardcore: m.is_hardcore,
                pinned: false,
            };
            s.snapshot_rows.push(row.clone());
            s.channels[ch_idx].current = Some(id);
            s.held.insert((device, channel.id.clone()), id);
            return Ok(PushOutcome::Created(snapshot_view(&s, &row)));
        }
        // Stale: keep the push as a branch.
        let id = s.id();
        let row = FakeSnapshot {
            id,
            kind: SnapshotKind::Branch,
            channel_id: channel.id.clone(),
            parent: m.parent_snapshot_id,
            device: Some(device),
            created_at: now,
            save_id,
            is_hardcore: m.is_hardcore,
            pinned: false,
        };
        s.snapshot_rows.push(row.clone());
        let current = channel
            .current
            .and_then(|c| s.snapshot_rows.iter().find(|x| x.id == c))
            .map(|x| snapshot_view(&s, x));
        Ok(PushOutcome::Branched {
            current,
            branch: snapshot_view(&s, &row),
        })
    }
}

fn op_for(save: &FakeSave, action: NegotiateAction, reason: &str) -> SyncOperation {
    SyncOperation {
        action,
        rom_id: save.rom_id,
        save_id: Some(save.id),
        file_name: save.file_name.clone(),
        slot: save.slot.clone(),
        emulator: save.emulator.clone(),
        reason: reason.into(),
        server_updated_at: Some(save.updated_at),
        server_content_hash: Some(save.content_hash.clone()),
    }
}

/// Keep the newest `keep` versions of one lineage of a slot; the rest become
/// tombstones.
fn prune(
    s: &mut Inner,
    rom_id: GameId,
    slot: &str,
    emulator: Option<&str>,
    ext: &str,
    keep: usize,
    now: DateTime<Utc>,
) {
    let mut lineage: Vec<FakeSave> = s
        .saves
        .iter()
        .filter(|x| {
            x.rom_id == rom_id
                && x.slot.as_deref() == Some(slot)
                && x.emulator.as_deref() == emulator
                && x.ext() == ext
                && x.channel_id.is_none()
        })
        .cloned()
        .collect();
    lineage.sort_by_key(|x| std::cmp::Reverse((x.updated_at, x.id)));
    for old in lineage.into_iter().skip(keep) {
        s.saves.retain(|x| x.id != old.id);
        s.syncs.retain(|(_, sid), _| *sid != old.id);
        remember_removed(s, rom_id, slot, &old.content_hash, now);
    }
}

impl SaveServer for FakeSaveServer {
    fn capabilities(&self) -> ServerCapabilities {
        ServerCapabilities {
            snapshots: self.lock().snapshots,
        }
    }

    fn negotiate(&self, req: NegotiateRequest) -> BoxFuture<'_, ServerResult<NegotiateResponse>> {
        Box::pin(async move {
            self.enter(FakeOp::Negotiate).await?;
            self.do_negotiate(req)
        })
    }

    fn upload_save(&self, req: UploadSave) -> BoxFuture<'_, ServerResult<ServerSave>> {
        Box::pin(async move {
            self.enter(FakeOp::UploadSave).await?;
            self.do_upload(req)
        })
    }

    fn download_save(
        &self,
        save_id: i64,
        device_id: String,
        _session_id: Option<i64>,
    ) -> BoxFuture<'_, ServerResult<Vec<u8>>> {
        Box::pin(async move {
            self.enter(FakeOp::DownloadSave).await?;
            let mut s = self.lock();
            if !s.devices.contains_key(&device_id) {
                return Err(ServerError::NotFound(format!("device {device_id}")));
            }
            let bytes = s
                .saves
                .iter()
                .find(|x| x.id == save_id)
                .map(|x| x.bytes.clone())
                .ok_or_else(|| ServerError::NotFound(format!("save {save_id}")))?;
            // optimistic=false: the baseline is not touched until the ack.
            match s.download_faults.pop_front() {
                Some(DownloadFault::Truncate) => Ok(bytes[..bytes.len() / 2].to_vec()),
                Some(DownloadFault::Disconnect) => {
                    Err(ServerError::Offline("connection reset mid-transfer".into()))
                }
                None => Ok(bytes),
            }
        })
    }

    fn ack_download(
        &self,
        save_id: i64,
        device_id: String,
        content_hash: String,
    ) -> BoxFuture<'_, ServerResult<()>> {
        Box::pin(async move {
            self.enter(FakeOp::AckDownload).await?;
            self.do_ack(save_id, device_id, content_hash)
        })
    }

    fn list_saves(
        &self,
        rom_id: GameId,
        device_id: String,
    ) -> BoxFuture<'_, ServerResult<Vec<ServerSave>>> {
        Box::pin(async move {
            self.enter(FakeOp::ListSaves).await?;
            let s = self.lock();
            Ok(s.saves
                .iter()
                .filter(|x| x.rom_id == rom_id && x.channel_id.is_none())
                .map(|x| save_view(&s, x, Some(&device_id)))
                .collect())
        })
    }

    fn complete_session(
        &self,
        session_id: i64,
        body: CompleteSession,
    ) -> BoxFuture<'_, ServerResult<Option<PlaySessionIngest>>> {
        Box::pin(async move {
            self.enter(FakeOp::CompleteSession).await?;
            let mut s = self.lock();
            let sess = s
                .sessions
                .get_mut(&session_id)
                .ok_or_else(|| ServerError::NotFound(format!("sync session {session_id}")))?;
            if sess.completed {
                return Err(ServerError::Http {
                    status: 400,
                    message: "Session is already completed".into(),
                });
            }
            sess.completed = true;
            sess.operations_completed = body.operations_completed;
            sess.operations_failed = body.operations_failed;
            let device = sess.device_id.clone();
            if body.play_sessions.is_empty() {
                return Ok(None);
            }
            Ok(Some(ingest(&mut s, &device, &body.play_sessions)))
        })
    }

    fn list_states(&self, rom_id: GameId) -> BoxFuture<'_, ServerResult<Vec<ServerStateFile>>> {
        Box::pin(async move {
            self.enter(FakeOp::ListStates).await?;
            let s = self.lock();
            Ok(s.states
                .iter()
                .filter(|x| x.rom_id == rom_id)
                .map(|x| ServerStateFile {
                    id: x.id,
                    rom_id: x.rom_id,
                    file_name: x.file_name.clone(),
                    emulator: Some(x.emulator.clone()),
                    core: x.core.clone(),
                    content_hash: Some(hash::content_hash(&x.bytes)),
                    file_size_bytes: x.bytes.len() as u64,
                    updated_at: x.updated_at,
                    origin_device_id: Some(x.origin_device.clone()),
                })
                .collect())
        })
    }

    fn upload_state(&self, req: UploadState) -> BoxFuture<'_, ServerResult<ServerStateFile>> {
        Box::pin(async move {
            self.enter(FakeOp::UploadState).await?;
            let now = self.now();
            let mut s = self.lock();
            // Upsert by file name: no history, no conflict check (5.4).
            let id = match s
                .states
                .iter()
                .position(|x| x.rom_id == req.rom_id && x.file_name == req.file_name)
            {
                Some(i) => {
                    let row = &mut s.states[i];
                    row.bytes = req.bytes.clone();
                    row.updated_at = now;
                    row.core = req.core.clone();
                    row.origin_device = req.device_id.clone();
                    row.id
                }
                None => {
                    let id = s.id();
                    s.states.push(FakeState {
                        id,
                        rom_id: req.rom_id,
                        file_name: req.file_name.clone(),
                        emulator: req.emulator.clone(),
                        core: req.core.clone(),
                        bytes: req.bytes.clone(),
                        updated_at: now,
                        origin_device: req.device_id.clone(),
                    });
                    id
                }
            };
            Ok(ServerStateFile {
                id,
                rom_id: req.rom_id,
                file_name: req.file_name,
                emulator: Some(req.emulator),
                core: req.core,
                content_hash: Some(hash::content_hash(&req.bytes)),
                file_size_bytes: req.bytes.len() as u64,
                updated_at: now,
                origin_device_id: Some(req.device_id),
            })
        })
    }

    fn download_state(&self, state_id: i64) -> BoxFuture<'_, ServerResult<Vec<u8>>> {
        Box::pin(async move {
            self.enter(FakeOp::DownloadState).await?;
            self.lock()
                .states
                .iter()
                .find(|x| x.id == state_id)
                .map(|x| x.bytes.clone())
                .ok_or_else(|| ServerError::NotFound(format!("state {state_id}")))
        })
    }

    fn post_play_sessions(
        &self,
        device_id: String,
        sessions: Vec<PlaySessionEntry>,
    ) -> BoxFuture<'_, ServerResult<PlaySessionIngest>> {
        Box::pin(async move {
            self.enter(FakeOp::PostPlaySessions).await?;
            if sessions.len() > 100 {
                return Err(ServerError::Http {
                    status: 422,
                    message: "at most 100 sessions per call".into(),
                });
            }
            let mut s = self.lock();
            Ok(ingest(&mut s, &device_id, &sessions))
        })
    }

    fn list_channels(
        &self,
        rom_file_ids: Vec<i64>,
        _device_id: String,
    ) -> BoxFuture<'_, ServerResult<Vec<Channel>>> {
        Box::pin(async move {
            self.enter(FakeOp::ListChannels).await?;
            let s = self.lock();
            if !s.snapshots {
                return Err(ServerError::Unsupported);
            }
            Ok(s.channels
                .iter()
                .filter(|c| rom_file_ids.contains(&c.rom_file_id))
                .map(|c| channel_view(&s, c))
                .collect())
        })
    }

    fn create_channel(
        &self,
        rom_file_id: i64,
        label: String,
        id: String,
    ) -> BoxFuture<'_, ServerResult<Channel>> {
        Box::pin(async move {
            self.enter(FakeOp::CreateChannel).await?;
            let mut s = self.lock();
            if !s.snapshots {
                return Err(ServerError::Unsupported);
            }
            if s.channels.iter().any(|c| c.id == id) {
                return Err(ServerError::Conflict(format!("channel {id} exists")));
            }
            let c = FakeChannel {
                id,
                label,
                rom_file_id,
                is_hardcore: false,
                current: None,
            };
            s.channels.push(c.clone());
            Ok(channel_view(&s, &c))
        })
    }

    fn push_snapshot(
        &self,
        device_id: String,
        manifest: SnapshotManifest,
        parts: Vec<SnapshotPart>,
    ) -> BoxFuture<'_, ServerResult<PushOutcome>> {
        Box::pin(async move {
            self.enter(FakeOp::PushSnapshot).await?;
            if !self.lock().snapshots {
                return Err(ServerError::Unsupported);
            }
            self.do_push(device_id, manifest, parts)
        })
    }

    fn get_snapshot(
        &self,
        id: i64,
        device_id: String,
        hold: bool,
    ) -> BoxFuture<'_, ServerResult<Snapshot>> {
        Box::pin(async move {
            self.enter(FakeOp::GetSnapshot).await?;
            let mut s = self.lock();
            if !s.snapshots {
                return Err(ServerError::Unsupported);
            }
            let row = s
                .snapshot_rows
                .iter()
                .find(|x| x.id == id)
                .cloned()
                .ok_or_else(|| ServerError::NotFound(format!("snapshot {id}")))?;
            if hold {
                s.held.insert((device_id, row.channel_id.clone()), id);
            }
            Ok(snapshot_view(&s, &row))
        })
    }

    fn pin_snapshot(&self, id: i64, pinned: bool) -> BoxFuture<'_, ServerResult<()>> {
        Box::pin(async move {
            self.enter(FakeOp::PinSnapshot).await?;
            let mut s = self.lock();
            if !s.snapshots {
                return Err(ServerError::Unsupported);
            }
            let row = s
                .snapshot_rows
                .iter_mut()
                .find(|x| x.id == id)
                .ok_or_else(|| ServerError::NotFound(format!("snapshot {id}")))?;
            row.pinned = pinned;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::TickingClock;

    fn server() -> (Arc<TickingClock>, FakeSaveServer) {
        let clock = Arc::new(TickingClock::seconds());
        let s = FakeSaveServer::new(clock.clone());
        s.add_device("a", "Handheld");
        s.add_device("b", "Desktop");
        (clock, s)
    }

    fn upload(dev: &str, bytes: &[u8], overwrite: bool) -> UploadSave {
        UploadSave {
            rom_id: GameId(1),
            slot: "autosave".into(),
            emulator: "snes9x".into(),
            file_name: "Game.srm".into(),
            device_id: dev.into(),
            content_hash: hash::md5_hex(bytes),
            overwrite,
            autocleanup_limit: None,
            session_id: None,
            bytes: bytes.to_vec(),
        }
    }

    fn client(hash: &str, at: DateTime<Utc>) -> ClientSave {
        ClientSave {
            rom_id: GameId(1),
            file_name: "Game.srm".into(),
            slot: "autosave".into(),
            emulator: "snes9x".into(),
            content_hash: hash.into(),
            updated_at: at,
            file_size_bytes: 1,
        }
    }

    fn negotiate(dev: &str, saves: Vec<ClientSave>) -> NegotiateRequest {
        NegotiateRequest {
            device_id: dev.into(),
            saves,
            rom_ids: Some(vec![GameId(1)]),
            emulators: Some(vec!["snes9x".into()]),
            restore_unlisted: false,
        }
    }

    #[tokio::test]
    async fn overwrite_false_guard_and_first_upload_into_a_filled_slot() {
        let (_, s) = server();
        let v1 = s.upload_save(upload("a", b"one", false)).await.unwrap();
        assert!(
            v1.file_name.starts_with("Game [2026-01-01_"),
            "{}",
            v1.file_name
        );
        // A's baseline is current: A may upload again.
        s.upload_save(upload("a", b"two", false)).await.unwrap();
        // B never synced: 409, even for its very first upload.
        assert!(matches!(
            s.upload_save(upload("b", b"bee", false)).await,
            Err(ServerError::Conflict(_))
        ));
        // overwrite=true always lands.
        let forced = s.upload_save(upload("b", b"bee", true)).await.unwrap();
        assert_eq!(s.slot_head(GameId(1), "autosave").unwrap().id, forced.id);
        // Now A is behind.
        assert!(matches!(
            s.upload_save(upload("a", b"three", false)).await,
            Err(ServerError::Conflict(_))
        ));
        assert_eq!(s.slot_versions(GameId(1), "autosave").len(), 3);
    }

    #[tokio::test]
    async fn content_dedup_promotes_to_head_without_a_new_row() {
        let (_, s) = server();
        let v1 = s.upload_save(upload("a", b"one", false)).await.unwrap();
        s.upload_save(upload("a", b"two", false)).await.unwrap();
        let again = s.upload_save(upload("a", b"one", false)).await.unwrap();
        assert_eq!(again.id, v1.id);
        assert_eq!(s.slot_versions(GameId(1), "autosave").len(), 2);
        assert_eq!(s.slot_head(GameId(1), "autosave").unwrap().id, v1.id);
    }

    #[tokio::test]
    async fn negotiate_verdicts() {
        let (clock, s) = server();
        // Empty server: upload.
        let r = s
            .negotiate(negotiate("a", vec![client("h1", clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Upload);
        let v1 = s.upload_save(upload("a", b"one", false)).await.unwrap();
        let h1 = v1.content_hash.clone().unwrap();
        // Identical content: no_op, and B gets a baseline recorded.
        let r = s
            .negotiate(negotiate("b", vec![client(&h1, clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::NoOp);
        assert_eq!(
            s.baseline("b", v1.id).unwrap().last_sync_hash.as_deref(),
            Some(h1.as_str())
        );
        // A changed locally after its baseline: upload.
        let r = s
            .negotiate(negotiate("a", vec![client("h2", clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Upload);
        // A listing nothing: B never synced it ... but A did; unlisted and unchanged → nothing.
        let r = s.negotiate(negotiate("a", vec![])).await.unwrap();
        assert!(r.operations.is_empty());
        // A device without a baseline listing nothing: download.
        s.add_device("c", "TV");
        let r = s.negotiate(negotiate("c", vec![])).await.unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Download);
        // No baseline, different content: timestamps decide.
        let older = DateTime::<Utc>::UNIX_EPOCH;
        let r = s
            .negotiate(negotiate("c", vec![client("hc", older)]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Download);
        let r = s
            .negotiate(negotiate("c", vec![client("hc", clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Upload);
        // Both changed since the baseline: conflict.
        let v2 = s.upload_save(upload("b", b"bee", true)).await.unwrap();
        assert!(v2.updated_at > v1.updated_at);
        let r = s
            .negotiate(negotiate("a", vec![client("h3", clock.now())]))
            .await
            .unwrap();
        // A's baseline is on v1, not v2: no history for v2, client newer.
        assert_eq!(r.operations[0].action, NegotiateAction::Upload);
    }

    #[tokio::test]
    async fn negotiate_three_way_against_the_baseline() {
        let (clock, s) = server();
        let v1 = s.upload_save(upload("a", b"one", false)).await.unwrap();
        let h1 = v1.content_hash.clone().unwrap();
        // A's baseline: v1. A changed and the server did not: upload.
        let r = s
            .negotiate(negotiate("a", vec![client("new", clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Upload);
        // A unchanged: no_op.
        let r = s
            .negotiate(negotiate("a", vec![client(&h1, clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::NoOp);
        // The baseline hash proves the client unchanged even with a newer time.
        let removed = HashMap::new();
        let at = clock.now();
        let (a, _) = compare_save_state(
            Some("x"),
            at,
            Some("y"),
            at,
            Some(at),
            Some("x"),
            Some("z"),
            &removed,
        );
        assert_eq!(a, NegotiateAction::NoOp);
        let later = at + chrono::Duration::seconds(5);
        let (a, _) = compare_save_state(
            Some("x2"),
            later,
            Some("y2"),
            later,
            Some(at),
            Some("x"),
            Some("y"),
            &removed,
        );
        assert_eq!(a, NegotiateAction::Conflict);
        let (a, _) = compare_save_state(
            Some("x"),
            later,
            Some("y2"),
            later,
            Some(at),
            Some("x"),
            Some("y"),
            &removed,
        );
        assert_eq!(a, NegotiateAction::Download);
        // Equal times, different content, no baseline: conflict.
        let (a, _) = compare_save_state(Some("p"), at, Some("q"), at, None, None, None, &removed);
        assert_eq!(a, NegotiateAction::Conflict);
    }

    #[tokio::test]
    async fn tombstones_turn_into_download_or_delete() {
        let (clock, s) = server();
        let old_time = clock.now();
        let v1 = s.upload_save(upload("a", b"one", false)).await.unwrap();
        let h1 = v1.content_hash.clone().unwrap();
        s.upload_save(upload("a", b"two", false)).await.unwrap();
        // The user deletes v1 on the web UI; a device still holding it (from
        // before the deletion) is told to download the current version.
        s.delete_save(v1.id);
        let r = s
            .negotiate(negotiate("b", vec![client(&h1, old_time)]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Download);
        // Delete every version: a holder of a removed version gets `delete`.
        let head = s.slot_head(GameId(1), "autosave").unwrap();
        s.delete_save(head.id);
        let r = s
            .negotiate(negotiate("b", vec![client(&h1, old_time)]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Delete);
        // The same bytes written after the deletion are new progress: upload.
        let r = s
            .negotiate(negotiate("b", vec![client(&h1, clock.now())]))
            .await
            .unwrap();
        assert_eq!(r.operations[0].action, NegotiateAction::Upload);
    }

    #[tokio::test]
    async fn download_is_not_optimistic_and_ack_records_the_baseline() {
        let (_, s) = server();
        let v1 = s.upload_save(upload("a", b"one", false)).await.unwrap();
        let bytes = s.download_save(v1.id, "b".into(), None).await.unwrap();
        assert_eq!(bytes, b"one");
        assert!(
            s.baseline("b", v1.id).is_none(),
            "a plain fetch records nothing"
        );
        s.ack_download(v1.id, "b".into(), hash::md5_hex(b"one"))
            .await
            .unwrap();
        let b = s.baseline("b", v1.id).unwrap();
        assert_eq!(
            b.last_sync_hash.as_deref(),
            Some(hash::md5_hex(b"one").as_str())
        );
        assert_eq!(b.last_synced_at, v1.updated_at);
        // Now B may upload on top.
        s.upload_save(upload("b", b"bee", false)).await.unwrap();
        // An ack with the wrong hash records no hashes.
        s.ack_download(v1.id, "a".into(), "wrong".into())
            .await
            .unwrap();
        assert_eq!(s.baseline("a", v1.id).unwrap().last_sync_hash, None);
    }

    #[tokio::test]
    async fn retention_per_lineage_records_tombstones() {
        let (_, s) = server();
        for i in 0..5u8 {
            let mut u = upload("a", &[i; 3], false);
            u.autocleanup_limit = Some(3);
            s.upload_save(u).await.unwrap();
        }
        assert_eq!(s.slot_versions(GameId(1), "autosave").len(), 3);
    }

    #[tokio::test]
    async fn faults_and_call_log() {
        let (_, s) = server();
        let v1 = s
            .upload_save(upload("a", b"0123456789", false))
            .await
            .unwrap();
        s.fault_next_download(DownloadFault::Truncate);
        assert_eq!(
            s.download_save(v1.id, "b".into(), None).await.unwrap(),
            b"01234"
        );
        s.fault_next_download(DownloadFault::Disconnect);
        assert!(matches!(
            s.download_save(v1.id, "b".into(), None).await,
            Err(ServerError::Offline(_))
        ));
        s.fail_next(FakeOp::Negotiate, ServerError::Unauthorized);
        assert_eq!(
            s.negotiate(negotiate("a", vec![])).await.unwrap_err(),
            ServerError::Unauthorized
        );
        s.set_offline(true);
        assert!(matches!(
            s.list_saves(GameId(1), "a".into()).await,
            Err(ServerError::Offline(_))
        ));
        assert_eq!(
            s.calls(),
            vec![
                FakeOp::UploadSave,
                FakeOp::DownloadSave,
                FakeOp::DownloadSave,
                FakeOp::Negotiate,
                FakeOp::ListSaves
            ]
        );
    }

    #[tokio::test]
    async fn play_sessions_are_idempotent_on_whole_second_start() {
        let (clock, s) = server();
        let start = clock.now() + chrono::Duration::milliseconds(250);
        let e = PlaySessionEntry {
            rom_id: GameId(1),
            save_slot: None,
            start_time: start,
            end_time: start + chrono::Duration::seconds(60),
            duration_ms: 60_000,
        };
        let r = s
            .post_play_sessions("a".into(), vec![e.clone()])
            .await
            .unwrap();
        assert_eq!(r.created_count, 1);
        let r = s.post_play_sessions("a".into(), vec![e]).await.unwrap();
        assert_eq!((r.created_count, r.skipped_count), (0, 1));
        assert_eq!(s.play_sessions().len(), 1);
        let too_many = vec![s.play_sessions()[0].entry.clone(); 101];
        assert!(s.post_play_sessions("a".into(), too_many).await.is_err());
    }

    #[tokio::test]
    async fn snapshots_cas_missing_parts_and_branches() {
        let clock = Arc::new(TickingClock::seconds());
        let s = FakeSaveServer::new_v55(clock);
        s.add_device("a", "Handheld");
        s.add_device("b", "Desktop");
        assert!(s.capabilities().snapshots);
        let ch = s
            .create_channel(5, "default".into(), uuid::Uuid::now_v7().to_string())
            .await
            .unwrap();
        let manifest = |hash: &str, expected: ExpectedCurrent| SnapshotManifest {
            rom_file_id: 5,
            channel_id: Some(ch.id.clone()),
            label: None,
            expected_current_id: expected,
            parent_snapshot_id: None,
            save: Some(ManifestSave {
                hash: hash.into(),
                shape: "SINGLE".into(),
                format: "native".into(),
            }),
            states: BTreeMap::new(),
            is_hardcore: false,
            approve_hardcore_downgrade: false,
            emulator: Some("snes9x".into()),
            core: None,
        };
        let h1 = hash::md5_hex(b"one");
        let out = s
            .push_snapshot("a".into(), manifest(&h1, ExpectedCurrent::Empty), vec![])
            .await
            .unwrap();
        assert_eq!(out, PushOutcome::Missing(vec!["save".into()]));
        let part = SnapshotPart {
            name: "save".into(),
            bytes: b"one".to_vec(),
        };
        let PushOutcome::Created(s1) = s
            .push_snapshot(
                "a".into(),
                manifest(&h1, ExpectedCurrent::Empty),
                vec![part],
            )
            .await
            .unwrap()
        else {
            panic!("expected created")
        };
        // Same content again: unchanged.
        let out = s
            .push_snapshot(
                "a".into(),
                manifest(&h1, ExpectedCurrent::Id(s1.id)),
                vec![],
            )
            .await
            .unwrap();
        assert!(matches!(out, PushOutcome::Unchanged(_)));
        // B pushes expecting an empty channel: branched, kept.
        let h2 = hash::md5_hex(b"two");
        let part2 = SnapshotPart {
            name: "save".into(),
            bytes: b"two".to_vec(),
        };
        let out = s
            .push_snapshot(
                "b".into(),
                manifest(&h2, ExpectedCurrent::Empty),
                vec![part2],
            )
            .await
            .unwrap();
        let PushOutcome::Branched { current, branch } = out else {
            panic!("expected a branch")
        };
        assert_eq!(current.unwrap().id, s1.id);
        assert_eq!(branch.kind, SnapshotKind::Branch);
        assert_eq!(s.channels_of(5)[0].current_snapshot_id, Some(s1.id));
        // Hold and download through the save content route.
        let got = s.get_snapshot(s1.id, "b".into(), true).await.unwrap();
        let save_id = got.save.unwrap().id;
        assert_eq!(
            s.download_save(save_id, "b".into(), None).await.unwrap(),
            b"one"
        );
        // Inferred expected current: B now holds s1, so its push lands.
        let out = s
            .push_snapshot("b".into(), manifest(&h2, ExpectedCurrent::Infer), vec![])
            .await
            .unwrap();
        assert!(matches!(out, PushOutcome::Created(_)), "{out:?}");
    }
}
