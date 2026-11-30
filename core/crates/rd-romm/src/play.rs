//! Play sessions and "now playing" presence (design 03 §3.15).

use chrono::{DateTime, Utc};
use rd_model::{DeviceId, GameId};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::client::{Query, RommClient};
use crate::error::Result;
use crate::ids::PlaySessionId;
use crate::time;

/// RomM's cap on play sessions per `POST /api/play-sessions`.
pub const MAX_PLAY_SESSIONS_PER_REQUEST: usize = 100;

/// One play session to upload. Times are sent in whole seconds (UTC): the
/// server truncates them and de-duplicates on
/// `(user, device, rom, start_time)`, so a retry is reported as `duplicate`
/// and counted in `skipped_count`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySessionEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rom_id: Option<GameId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_slot: Option<String>,
    #[serde(with = "time::seconds")]
    pub start_time: DateTime<Utc>,
    #[serde(with = "time::seconds")]
    pub end_time: DateTime<Utc>,
    pub duration_ms: i64,
}

/// What happened to one uploaded session.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaySessionIngestResult {
    /// Index in the request.
    pub index: usize,
    /// `created`, or `duplicate` (already recorded; counted in `skipped_count`).
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub status: String,
    #[serde(default)]
    pub id: Option<PlaySessionId>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub detail: Option<String>,
}

/// The answer to `POST /api/play-sessions`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct PlaySessionIngest {
    #[serde(deserialize_with = "crate::de::nullable")]
    pub results: Vec<PlaySessionIngestResult>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub created_count: i64,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub skipped_count: i64,
}

/// A recorded play session.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaySession {
    pub id: PlaySessionId,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub device_id: Option<String>,
    #[serde(default)]
    pub rom_id: Option<GameId>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub save_slot: Option<String>,
    #[serde(default, with = "time::opt")]
    pub start_time: Option<DateTime<Utc>>,
    #[serde(default, with = "time::opt")]
    pub end_time: Option<DateTime<Utc>>,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    pub duration_ms: i64,
    #[serde(default, with = "time::opt")]
    pub created_at: Option<DateTime<Utc>>,
}

/// Filters for `GET /api/play-sessions`. With a time window, `limit` is
/// ignored and every matching session comes back.
#[derive(Debug, Clone, Default)]
pub struct PlaySessionQuery {
    pub rom_id: Option<GameId>,
    pub device_id: Option<DeviceId>,
    /// Sessions that started at or after this time.
    pub start_after: Option<DateTime<Utc>>,
    /// Sessions that started at or before this time.
    pub end_before: Option<DateTime<Utc>>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// A "now playing" entry.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ActivityEntry {
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub user_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub username: String,
    #[serde(deserialize_with = "crate::de::lenient_i64")]
    pub rom_id: Option<i64>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub rom_name: String,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub device_id: String,
    #[serde(with = "time::opt")]
    pub started_at: Option<DateTime<Utc>>,
}

impl RommClient {
    /// `POST /api/play-sessions`, split into batches of 100. Results are
    /// merged; their `index` refers to `sessions`. Without `device_id` a
    /// device-bound token's device is used.
    pub async fn record_play_sessions(
        &self,
        device_id: Option<&DeviceId>,
        sessions: &[PlaySessionEntry],
    ) -> Result<PlaySessionIngest> {
        let mut total = PlaySessionIngest::default();
        for (n, chunk) in sessions.chunks(MAX_PLAY_SESSIONS_PER_REQUEST).enumerate() {
            let mut body = json!({ "sessions": chunk });
            if let Some(d) = device_id {
                body["device_id"] = json!(d.0);
            }
            let rb = self.post(self.api(&["play-sessions"])).json(&body);
            let part: PlaySessionIngest = self.call_json(rb, "play sessions").await?;
            let base = n * MAX_PLAY_SESSIONS_PER_REQUEST;
            total.created_count += part.created_count;
            total.skipped_count += part.skipped_count;
            total.results.extend(part.results.into_iter().map(|mut r| {
                r.index += base;
                r
            }));
        }
        Ok(total)
    }

    /// `GET /api/play-sessions`. RomM has no per-ROM total; sum them.
    pub async fn play_sessions(&self, query: &PlaySessionQuery) -> Result<Vec<PlaySession>> {
        let mut q = Query::new();
        q.opt("rom_id", query.rom_id.map(|r| r.0));
        q.opt("device_id", query.device_id.as_ref().map(|d| d.0.as_str()));
        q.opt(
            "start_after",
            query.start_after.as_ref().map(time::format_query),
        );
        q.opt(
            "end_before",
            query.end_before.as_ref().map(time::format_query),
        );
        q.opt("limit", query.limit);
        q.opt("offset", query.offset);
        let rb = self.get(self.api(&["play-sessions"])).query(q.as_slice());
        self.call_json(rb, "play sessions").await
    }

    /// `POST /api/activity/heartbeat`: "now playing". RomM keeps it for 90 s,
    /// so send it about every 60 s while a game runs.
    pub async fn activity_heartbeat(
        &self,
        rom_id: GameId,
        device_id: &DeviceId,
    ) -> Result<ActivityEntry> {
        let rb = self
            .post(self.api(&["activity", "heartbeat"]))
            .json(&json!({ "rom_id": rom_id, "device_id": device_id.0 }));
        self.call_json(rb, "activity").await
    }

    /// `DELETE /api/activity/heartbeat`: the game ended.
    pub async fn clear_activity(&self, device_id: &DeviceId) -> Result<()> {
        let rb = self
            .delete(self.api(&["activity", "heartbeat"]))
            .query(&[("device_id", device_id.0.as_str())]);
        self.call_empty(rb).await
    }
}
