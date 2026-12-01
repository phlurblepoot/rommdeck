//! Read models built from the database and the paired server.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{Connection, OptionalExtension};
use rd_model::GameId;
use rd_sync::conflict::PendingConflict;
use rd_sync::ledger::{self, KIND_SAVE};
use rd_sync::pending;
use rd_sync::vault::{self, LineKey, SaveVersion};

use crate::Shared;
use crate::account::Account;
use crate::error::Result;
use crate::views::*;

pub fn status(s: &Shared) -> CoreStatus {
    match s.account() {
        Some(a) => {
            let r = a.record();
            let library_ready = r.last_full_sync_at.is_some();
            let (sync, sync_waiting, sync_conflicts) = crate::sync_center::status_counts(s, true);
            CoreStatus {
                paired: true,
                server_url: r.url().map(str::to_owned),
                username: r.username.clone(),
                server_version: a
                    .client
                    .cached_server_info()
                    .map(|i| i.version_string)
                    .or(r.version.clone()),
                online: s.is_online(),
                library_ready,
                sync,
                sync_waiting,
                sync_conflicts,
            }
        }
        None => CoreStatus {
            paired: false,
            server_url: None,
            username: None,
            server_version: None,
            online: false,
            library_ready: false,
            sync: crate::sync_center::SyncState::Offline,
            sync_waiting: 0,
            sync_conflicts: 0,
        },
    }
}

fn session_minutes(c: &Connection, session: Option<i64>) -> Result<Option<u32>> {
    let Some(id) = session else {
        return Ok(None);
    };
    let ms: Option<Option<i64>> = c
        .query_row(
            "SELECT duration_ms FROM play_session WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(ms.flatten().map(|ms| (ms.max(0) / 60_000) as u32))
}

/// The prompt's view of a stored conflict.
pub fn conflict_view(s: &Shared, a: &Account, c: &PendingConflict) -> Result<ConflictView> {
    let game = c.line.game_id;
    let game_name = a
        .library
        .game(game)?
        .map(|g| g.name)
        .unwrap_or_else(|| format!("Game {}", game.0));
    let (local, minutes) = s.with_db(|conn| {
        let local = match c.local_version_id {
            Some(id) => vault::get(conn, id)?,
            None => None,
        };
        let minutes = session_minutes(conn, local.as_ref().and_then(|v| v.session_id))?;
        Ok((local, minutes))
    })?;
    let own = a.device_id.0.as_str();
    Ok(ConflictView {
        id: c.id,
        game_id: game,
        game_name,
        slot: c.line.slot.clone(),
        emulator: c.line.lineage.emulator.clone(),
        local: ConflictSide {
            device: Some(
                match local.as_ref().and_then(|v| v.origin_device.as_deref()) {
                    Some(d) if d != own => d.to_owned(),
                    _ => s.device_name(),
                },
            ),
            time: local.as_ref().map(|v| v.created_at),
            playtime_minutes: minutes,
            screenshot_path: None,
        },
        server: ConflictSide {
            device: c.server_device.clone(),
            time: c.server_time,
            playtime_minutes: None,
            screenshot_path: None,
        },
        context: c.context,
    })
}

pub fn pending_conflicts(s: &Shared) -> Result<Vec<ConflictView>> {
    let Some(a) = s.account() else {
        return Ok(Vec::new());
    };
    a.sync
        .pending_conflicts(None)?
        .iter()
        .map(|c| conflict_view(s, &a, c))
        .collect()
}

/// One conflict by id, open or not.
pub fn conflict(s: &Shared, id: i64) -> Result<PendingConflict> {
    s.with_db(|c| Ok(rd_sync::conflict::get(c, id)?))
}

pub(crate) fn line_badge(
    line: &LineKey,
    versions: &[SaveVersion],
    conflicts: &[PendingConflict],
    pending_reason: Option<&str>,
) -> SyncBadge {
    if conflicts.iter().any(|c| &c.line == line) {
        return SyncBadge::Conflict;
    }
    match pending_reason {
        Some("offline") => return SyncBadge::Offline,
        // Transient: another sync or the running game held the line; the
        // head says where it stands.
        Some("conflict" | "busy" | "deferred") | None => {}
        Some(_) => return SyncBadge::Pending,
    }
    match versions.iter().find(|v| v.is_head) {
        Some(h) if h.dirty => SyncBadge::Pending,
        Some(_) => SyncBadge::Synced,
        None => SyncBadge::None,
    }
}

pub fn game_saves(s: &Shared, game: GameId) -> Result<Vec<SaveLineView>> {
    let Some(a) = s.account() else {
        return Ok(Vec::new());
    };
    let history = a.sync.history(game)?;
    let conflicts = a.sync.pending_conflicts(Some(game))?;
    let own = a.device_id.0.clone();
    let device_name = s.device_name();
    let mut lines: BTreeMap<(String, String, String), Vec<SaveVersion>> = BTreeMap::new();
    for v in history {
        lines
            .entry((
                v.line.slot.clone(),
                v.line.lineage.emulator.clone(),
                v.line.lineage.ext.clone(),
            ))
            .or_default()
            .push(v);
    }
    s.with_db(|c| {
        let pending = pending::get(c, a.server_id, game)?;
        let mut out = Vec::new();
        for ((slot, emulator, ext), versions) in lines {
            let line = versions[0].line.clone();
            let agreed: Option<DateTime<Utc>> =
                ledger::get(c, &line, KIND_SAVE)?.map(|e| e.agreed_at);
            out.push(SaveLineView {
                status: line_badge(
                    &line,
                    &versions,
                    &conflicts,
                    pending.as_ref().map(|p| p.reason.as_str()),
                ),
                slot,
                emulator,
                ext,
                last_synced: agreed,
                versions: versions
                    .iter()
                    .map(|v| SaveVersionView {
                        id: v.id,
                        created_at: v.created_at,
                        device: Some(match v.origin_device.as_deref() {
                            Some(d) if d != own => d.to_owned(),
                            _ => device_name.clone(),
                        }),
                        source: v.source,
                        size: v.size,
                        is_head: v.is_head,
                        pinned: v.pinned,
                        on_server: !v.dirty && v.server_ref.is_some(),
                    })
                    .collect(),
            });
        }
        // The line being played first.
        out.sort_by_key(|l| (l.slot != rd_model::Slot::AUTOSAVE, l.slot.clone()));
        Ok(out)
    })
}

pub fn emulators(s: &Shared) -> Result<Vec<EmulatorView>> {
    let installs = s.with_db(|c| s.env.installs(c))?;
    Ok(s.env.views(&installs))
}

pub fn game_player(s: &Shared, game: GameId) -> Result<Option<PlayerView>> {
    let a = s.require_account()?;
    let Some(info) = a.library.game(game)? else {
        return Ok(None);
    };
    let chosen = s.with_db(|c| s.env.choose(c, a.server_id, &info))?;
    Ok(match chosen {
        Ok(chosen) => {
            let name = s
                .env
                .emulator(&chosen.player.emulator)
                .map(|e| e.name.clone())
                .unwrap_or_else(|| chosen.player.emulator.clone());
            Some(PlayerView {
                player_id: chosen.player.id(),
                name,
                installed: true,
            })
        }
        Err(_) => {
            // The catalog's first choice, not installed.
            let platform = s.env.platform_id(&info);
            platform
                .as_deref()
                .and_then(|p| s.env.catalog.players_for(p, s.os).first().copied().cloned())
                .map(|p| PlayerView {
                    name: s
                        .env
                        .emulator(&p.emulator)
                        .map(|e| e.name.clone())
                        .unwrap_or_else(|| p.emulator.clone()),
                    player_id: p.id(),
                    installed: false,
                })
        }
    })
}

pub fn settings(s: &Shared) -> Result<SettingsView> {
    let st = status(s);
    Ok(SettingsView {
        server_url: st.server_url,
        username: st.username,
        device_name: s.device_name(),
        emulators: emulators(s)?,
        states_mode: "off".into(),
    })
}
