//! The Sync center (design 05 §5.5) and the status bar's sync indicator
//! (05 §5.1): what waits to sync and why, open conflicts, the last sync of
//! each game, and one state word for the whole app.
//!
//! "Waiting" counts the same games as the Home Sync widget and the game
//! badges ([`crate::browse::badges`]): a save not yet on the server (a dirty
//! vault head), or sync work that could not finish (`sync_pending`, except
//! transient rows that only say another sync or the running game held the
//! line).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{Connection, params};
use rd_model::{GameId, ServerId};
use rd_sync::clock::parse_db_time;

use crate::error::Result;
use crate::views::{ConflictView, SyncBadge};
use crate::{Shared, browse, queries};

/// The status bar's sync indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    /// Nothing waits.
    Synced,
    /// A library sync or a save reconcile is running.
    Syncing,
    /// Saves wait to upload (or a transfer to retry) while the server is up.
    Waiting,
    /// The server does not answer (or no server is paired).
    Offline,
    /// A save conflict waits for the user.
    Conflict,
}

/// The indicator's state. A conflict needs the user, so it shows first; an
/// unreachable server explains any waiting; then work in progress; then
/// work left.
pub fn sync_state(
    paired: bool,
    online: bool,
    syncing: bool,
    waiting: u32,
    conflicts: u32,
) -> SyncState {
    if conflicts > 0 {
        SyncState::Conflict
    } else if !paired || !online {
        SyncState::Offline
    } else if syncing {
        SyncState::Syncing
    } else if waiting > 0 {
        SyncState::Waiting
    } else {
        SyncState::Synced
    }
}

/// Why a game waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitReason {
    /// A save made here is not on the server yet.
    Upload,
    /// The server did not answer.
    Offline,
    /// A transfer failed or the server's answer was unusable; retried.
    Retry,
    /// The server refused the token: reconnect.
    Reconnect,
    /// RommDeck cannot read the save's folder.
    Unreadable,
}

/// The reason to show for a game, from its `sync_pending` reason code and
/// whether its vault head is dirty. None: the game does not wait.
pub fn wait_reason(pending: Option<&str>, dirty_head: bool) -> Option<WaitReason> {
    match pending {
        Some("offline") => Some(WaitReason::Offline),
        Some("unauthorized") => Some(WaitReason::Reconnect),
        Some("unreadable") => Some(WaitReason::Unreadable),
        // Transient (another sync, the running game) or shown as a conflict.
        Some("busy" | "deferred" | "conflict") | None => dirty_head.then_some(WaitReason::Upload),
        Some(_) => Some(WaitReason::Retry),
    }
}

/// One game in the Sync center's waiting list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingView {
    pub game_id: GameId,
    pub game_name: String,
    pub reason: WaitReason,
    /// The error, for retries and unreadable folders.
    pub detail: Option<String>,
    /// Since when it waits.
    pub since: Option<DateTime<Utc>>,
}

/// When a game's saves last agreed with the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentSyncView {
    pub game_id: GameId,
    pub game_name: String,
    pub at: DateTime<Utc>,
}

/// Everything the Sync center shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOverview {
    pub state: SyncState,
    pub online: bool,
    pub syncing: bool,
    /// Oldest first.
    pub waiting: Vec<WaitingView>,
    /// Oldest first.
    pub conflicts: Vec<ConflictView>,
    /// Newest first, at most [`RECENT_LIMIT`].
    pub recent: Vec<RecentSyncView>,
    /// The last finished reconcile or save transfer.
    pub last_sync: Option<DateTime<Utc>>,
    /// "Sync now" can run: paired, online and not already syncing.
    pub can_sync_now: bool,
}

/// Games listed under "last synced".
pub const RECENT_LIMIT: usize = 20;

/// Games waiting and games in conflict, as the badges count them.
pub(crate) fn counts(c: &Connection, server: ServerId) -> Result<(u32, u32)> {
    let badges = browse::badges(c, server)?;
    let n = |f: fn(SyncBadge) -> bool| badges.values().filter(|b| f(**b)).count() as u32;
    Ok((
        n(|b| matches!(b, SyncBadge::Pending | SyncBadge::Offline)),
        n(|b| b == SyncBadge::Conflict),
    ))
}

/// The indicator's state and counts for [`crate::CoreStatus`].
pub(crate) fn status_counts(s: &Shared, paired: bool) -> (SyncState, u32, u32) {
    let online = s.is_online();
    let syncing = s.is_syncing();
    let (waiting, conflicts) = match s.account() {
        Some(a) => s.with_db(|c| counts(c, a.server_id)).unwrap_or_else(|e| {
            tracing::debug!(error = %e, "sync counts unavailable");
            (0, 0)
        }),
        None => (0, 0),
    };
    (
        sync_state(paired, online, syncing, waiting, conflicts),
        waiting,
        conflicts,
    )
}

struct Rows {
    pending: Vec<rd_sync::pending::PendingGame>,
    dirty: HashMap<i64, DateTime<Utc>>,
    badges: HashMap<i64, SyncBadge>,
    recent: Vec<(i64, DateTime<Utc>)>,
    last_agreed: Option<DateTime<Utc>>,
    names: HashMap<i64, String>,
}

fn rows(c: &Connection, server: ServerId) -> Result<Rows> {
    let pending = rd_sync::pending::list(c, server)?;
    let mut dirty = HashMap::new();
    let mut stmt = c.prepare(
        "SELECT game_id, MIN(created_at) FROM save_version
          WHERE server_id = ?1 AND is_head = 1 AND dirty = 1 GROUP BY game_id",
    )?;
    for row in stmt.query_map(params![server.0], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
    })? {
        let (game, at) = row?;
        dirty.insert(game, parse_db_time(&at));
    }
    let mut stmt = c.prepare(
        "SELECT game_id, MAX(agreed_at) FROM sync_ledger
          WHERE server_id = ?1 AND agreed_local_hash IS NOT NULL AND agreed_at IS NOT NULL
          GROUP BY game_id ORDER BY 2 DESC, game_id LIMIT ?2",
    )?;
    let recent = stmt
        .query_map(params![server.0, RECENT_LIMIT as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .map(|r| r.map(|(g, at)| (g, parse_db_time(&at))))
        .collect::<rd_db::rusqlite::Result<Vec<_>>>()?;
    let last_agreed = recent.first().map(|(_, at)| *at);
    let badges = browse::badges(c, server)?;
    let mut ids: Vec<i64> = badges
        .iter()
        .filter(|(_, b)| matches!(b, SyncBadge::Pending | SyncBadge::Offline))
        .map(|(id, _)| *id)
        .collect();
    ids.extend(recent.iter().map(|(g, _)| *g));
    let mut names = HashMap::new();
    let mut stmt = c.prepare("SELECT name FROM game WHERE server_id = ?1 AND id = ?2")?;
    for id in ids {
        if let Ok(name) = stmt.query_row(params![server.0, id], |r| r.get::<_, String>(0)) {
            names.insert(id, name);
        }
    }
    Ok(Rows {
        pending,
        dirty,
        badges,
        recent,
        last_agreed,
        names,
    })
}

/// The Sync center's contents.
pub(crate) fn overview(s: &Shared) -> Result<SyncOverview> {
    let paired = s.account().is_some();
    let online = paired && s.is_online();
    let syncing = s.is_syncing();
    let Some(a) = s.account() else {
        return Ok(SyncOverview {
            state: sync_state(false, false, syncing, 0, 0),
            online: false,
            syncing,
            waiting: Vec::new(),
            conflicts: Vec::new(),
            recent: Vec::new(),
            last_sync: None,
            can_sync_now: false,
        });
    };
    let rows = s.with_db(|c| rows(c, a.server_id))?;
    let name = |id: i64| {
        rows.names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("Game {id}"))
    };
    let pending: BTreeMap<i64, &rd_sync::pending::PendingGame> =
        rows.pending.iter().map(|p| (p.game_id.0, p)).collect();
    let mut waiting: Vec<WaitingView> = rows
        .badges
        .iter()
        .filter(|(_, b)| matches!(b, SyncBadge::Pending | SyncBadge::Offline))
        .filter_map(|(&id, _)| {
            let p = pending.get(&id);
            let dirty = rows.dirty.get(&id);
            let reason = wait_reason(p.map(|p| p.reason.as_str()), dirty.is_some())?;
            Some(WaitingView {
                game_id: GameId(id),
                game_name: name(id),
                reason,
                detail: p.and_then(|p| p.detail.clone()),
                since: match (p.map(|p| p.since), dirty) {
                    (Some(a), Some(b)) => Some(a.min(*b)),
                    (a, b) => a.or(b.copied()),
                },
            })
        })
        .collect();
    waiting.sort_by_key(|x| (x.since, x.game_id));
    let conflicts = queries::pending_conflicts(s)?;
    let recent: Vec<RecentSyncView> = rows
        .recent
        .iter()
        .map(|&(id, at)| RecentSyncView {
            game_id: GameId(id),
            game_name: name(id),
            at,
        })
        .collect();
    let last_sync = match (s.last_reconcile(), rows.last_agreed) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    Ok(SyncOverview {
        state: sync_state(
            true,
            online,
            syncing,
            waiting.len() as u32,
            conflicts.len() as u32,
        ),
        online,
        syncing,
        waiting,
        conflicts,
        recent,
        last_sync,
        can_sync_now: online && !syncing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use SyncState as S;

    #[test]
    fn indicator_states() {
        // (paired, online, syncing, waiting, conflicts) -> state
        let table = [
            ((true, true, false, 0, 0), S::Synced),
            ((true, true, true, 0, 0), S::Syncing),
            ((true, true, true, 3, 0), S::Syncing),
            ((true, true, false, 3, 0), S::Waiting),
            ((true, false, false, 3, 0), S::Offline),
            ((true, false, true, 0, 0), S::Offline),
            ((false, false, false, 0, 0), S::Offline),
            ((true, true, false, 0, 1), S::Conflict),
            ((true, false, true, 5, 1), S::Conflict),
        ];
        for ((paired, online, syncing, waiting, conflicts), expected) in table {
            assert_eq!(
                sync_state(paired, online, syncing, waiting, conflicts),
                expected,
                "{paired} {online} {syncing} {waiting} {conflicts}"
            );
        }
    }

    #[test]
    fn wait_reasons() {
        use WaitReason as W;
        let table = [
            ((None, false), None),
            ((None, true), Some(W::Upload)),
            ((Some("offline"), false), Some(W::Offline)),
            ((Some("offline"), true), Some(W::Offline)),
            ((Some("unauthorized"), true), Some(W::Reconnect)),
            ((Some("unreadable"), false), Some(W::Unreadable)),
            ((Some("upload_failed"), true), Some(W::Retry)),
            ((Some("download_failed"), false), Some(W::Retry)),
            ((Some("write_failed"), false), Some(W::Retry)),
            ((Some("server_unknown"), false), Some(W::Retry)),
            ((Some("local"), false), Some(W::Retry)),
            ((Some("busy"), false), None),
            ((Some("busy"), true), Some(W::Upload)),
            ((Some("deferred"), true), Some(W::Upload)),
            ((Some("conflict"), false), None),
        ];
        for ((pending, dirty), expected) in table {
            assert_eq!(wait_reason(pending, dirty), expected, "{pending:?} {dirty}");
        }
    }
}
