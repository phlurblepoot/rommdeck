//! A small stateful fake of the RomM endpoints the library uses, served by
//! wiremock. It behaves like 5.5 (`rom_ids` hydration) or 5.4 (paging plus
//! `/roms/{id}/simple`) depending on the version it reports.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use rd_romm::{ApiToken, ClientConfig, RommClient, ServerUrl};
use serde_json::{Value, json};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

pub const T0: &str = "2026-11-01T10:00:00+00:00";

#[derive(Default)]
pub struct State {
    pub version: String,
    pub platforms: BTreeMap<i64, Value>,
    pub roms: BTreeMap<i64, Value>,
    pub collections: BTreeMap<i64, Value>,
    pub smart: BTreeMap<i64, Value>,
    pub firmware: Vec<Value>,
    /// Paths (with query) of every request, in order.
    pub log: Vec<String>,
    /// Answer these path prefixes with this status.
    pub fail: Vec<(String, u16)>,
    pub next_collection_id: i64,
}

#[derive(Clone)]
pub struct Fake(pub Arc<Mutex<State>>);

impl Fake {
    pub fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    pub fn add_platform(&self, id: i64, slug: &str, name: &str) {
        self.state().platforms.insert(
            id,
            json!({"id": id, "slug": slug, "fs_slug": slug, "name": name, "display_name": name,
                   "custom_name": "", "updated_at": T0, "category": "Console"}),
        );
    }

    /// A single-file game on `platform` (whose slug is looked up).
    pub fn add_rom(&self, id: i64, platform: i64, name: &str, updated: &str) {
        let slug = self.state().platforms[&platform]["slug"]
            .as_str()
            .unwrap()
            .to_owned();
        let fs_name = format!("{name} (USA).{slug}");
        let rom = json!({
            "id": id, "platform_id": platform, "platform_slug": slug, "platform_fs_slug": slug,
            "platform_display_name": slug.to_uppercase(),
            "name": name, "name_sort_key": name.to_lowercase(), "fs_name": fs_name,
            "fs_name_no_tags": name, "fs_name_no_ext": format!("{name} (USA)"), "fs_extension": slug,
            "fs_path": format!("roms/{slug}"), "full_path": format!("roms/{slug}/{fs_name}"),
            "fs_size_bytes": 1024, "has_multiple_files": false, "missing_from_fs": false,
            "path_cover_small": format!("/assets/romm/resources/roms/{platform}/{id}/cover/small.png?ts=1"),
            "path_cover_large": "",
            "metadatum": {"genres": ["Puzzle"], "companies": ["Acme Soft"], "first_release_date": 946684800000_i64 + id * 31_536_000_000_i64},
            "files": [{"id": id * 10, "rom_id": id, "file_name": fs_name, "file_path": format!("roms/{slug}"),
                       "full_path": format!("roms/{slug}/{fs_name}"), "file_size_bytes": 1024,
                       "sha1_hash": format!("{:040x}", id), "category": null}],
            "rom_user": {"id": -1},
            "created_at": updated, "updated_at": updated,
        });
        self.state().roms.insert(id, rom);
    }

    pub fn set_rom(&self, id: i64, f: impl FnOnce(&mut Value)) {
        f(self.state().roms.get_mut(&id).unwrap());
    }

    pub fn add_collection(&self, id: i64, name: &str, roms: &[i64], favorite: bool) {
        self.state().collections.insert(
            id,
            json!({"id": id, "name": name, "rom_ids": roms, "is_favorite": favorite, "is_smart": false,
                   "owner_username": "admin", "user_id": 1, "updated_at": T0}),
        );
    }

    pub fn add_smart(&self, id: i64, name: &str, roms: &[i64]) {
        self.state().smart.insert(
            id,
            json!({"id": id, "name": name, "rom_ids": roms, "is_smart": true,
                   "owner_username": "admin", "user_id": 1, "updated_at": T0}),
        );
    }

    pub fn fail(&self, prefix: &str, status: u16) {
        self.state().fail.push((prefix.to_owned(), status));
    }

    pub fn heal(&self) {
        self.state().fail.clear();
    }

    pub fn log(&self) -> Vec<String> {
        self.state().log.clone()
    }

    pub fn clear_log(&self) {
        self.state().log.clear();
    }
}

pub async fn start(version: &str) -> (MockServer, Fake, RommClient) {
    let server = MockServer::start().await;
    let fake = Fake(Arc::new(Mutex::new(State {
        version: version.to_owned(),
        next_collection_id: 100,
        ..State::default()
    })));
    Mock::given(any())
        .respond_with(fake.clone())
        .mount(&server)
        .await;
    let client = RommClient::with_token(
        ServerUrl::parse(&server.uri()).unwrap(),
        ClientConfig::default(),
        ApiToken::new("rmm_test").unwrap(),
    )
    .unwrap();
    (server, fake, client)
}

fn ts(v: &Value) -> Option<DateTime<Utc>> {
    v.as_str().and_then(rd_romm::time::parse_datetime)
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

impl Respond for Fake {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let mut s = self.0.lock().unwrap();
        let path = req.url.path().trim_end_matches('/').to_owned();
        let full = match req.url.query() {
            Some(q) => format!("{} {path}?{q}", req.method),
            None => format!("{} {path}", req.method),
        };
        s.log.push(full);
        if let Some((_, status)) = s.fail.iter().find(|(p, _)| path.starts_with(p.as_str())) {
            return ResponseTemplate::new(*status).set_body_json(json!({"detail": "injected"}));
        }
        let q: Vec<(String, String)> = req.url.query_pairs().into_owned().collect();
        let get = |k: &str| q.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
        let all = |k: &str| -> Vec<String> {
            q.iter()
                .filter(|(key, _)| key == k)
                .map(|(_, v)| v.clone())
                .collect()
        };
        let after = get("updated_after").and_then(|v| rd_romm::time::parse_datetime(&v));
        let newer = |v: &Value| after.is_none_or(|a| ts(&v["updated_at"]).is_some_and(|t| t > a));
        let method = req.method.as_str();
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        match (method, segs.as_slice()) {
            ("GET", ["api", "heartbeat"]) => ok(json!({"SYSTEM": {"VERSION": s.version}})),
            ("GET", ["api", "platforms"]) => {
                let mut out = Vec::new();
                for p in s.platforms.values().filter(|p| newer(p)) {
                    let mut p = p.clone();
                    let id = p["id"].as_i64().unwrap();
                    p["rom_count"] =
                        json!(s.roms.values().filter(|r| r["platform_id"] == id).count());
                    out.push(p);
                }
                ok(Value::Array(out))
            }
            ("GET", ["api", "platforms", "identifiers"]) => {
                ok(json!(s.platforms.keys().collect::<Vec<_>>()))
            }
            ("GET", ["api", "roms", "identifiers"]) => ok(json!(s.roms.keys().collect::<Vec<_>>())),
            ("GET", ["api", "collections", "identifiers"]) => {
                ok(json!(s.collections.keys().collect::<Vec<_>>()))
            }
            ("GET", ["api", "collections", "smart", "identifiers"]) => {
                ok(json!(s.smart.keys().collect::<Vec<_>>()))
            }
            ("GET", ["api", "collections"]) => ok(Value::Array(
                s.collections
                    .values()
                    .filter(|c| newer(c))
                    .cloned()
                    .collect(),
            )),
            ("GET", ["api", "collections", "smart"]) => ok(Value::Array(
                s.smart.values().filter(|c| newer(c)).cloned().collect(),
            )),
            ("POST", ["api", "collections"]) => {
                let id = s.next_collection_id;
                s.next_collection_id += 1;
                let c = json!({"id": id, "name": "Favourites", "rom_ids": [], "is_smart": false,
                               "is_favorite": get("is_favorite").as_deref() == Some("true"),
                               "owner_username": "admin", "user_id": 1, "updated_at": rd_romm::time::format_query(&Utc::now())});
                s.collections.insert(id, c.clone());
                ResponseTemplate::new(201).set_body_json(c)
            }
            (m @ ("POST" | "DELETE"), ["api", "collections", id, "roms"]) => {
                let id: i64 = id.parse().unwrap();
                let body: Value = serde_json::from_slice(&req.body).unwrap_or_default();
                let ids: HashSet<i64> = body["rom_ids"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default();
                let Some(c) = s.collections.get_mut(&id) else {
                    return ResponseTemplate::new(404)
                        .set_body_json(json!({"detail": "no collection"}));
                };
                let mut members: Vec<i64> = c["rom_ids"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_i64)
                    .collect();
                if m == "POST" {
                    members.extend(
                        ids.iter()
                            .copied()
                            .filter(|i| !members.contains(i))
                            .collect::<Vec<_>>(),
                    );
                } else {
                    members.retain(|i| !ids.contains(i));
                }
                c["rom_ids"] = json!(members);
                c["updated_at"] = json!(rd_romm::time::format_query(&Utc::now()));
                ok(c.clone())
            }
            ("GET", ["api", "firmware"]) => ok(Value::Array(s.firmware.clone())),
            ("GET", ["api", "roms", id, "simple"]) | ("GET", ["api", "roms", id]) => {
                match id.parse::<i64>().ok().and_then(|id| s.roms.get(&id)) {
                    Some(r) => {
                        let mut r = r.clone();
                        if segs.len() == 3 {
                            r["user_saves"] = json!([]);
                            r["user_states"] = json!([]);
                        }
                        ok(r)
                    }
                    None => {
                        ResponseTemplate::new(404).set_body_json(json!({"detail": "not found"}))
                    }
                }
            }
            ("GET", ["api", "roms"]) => {
                let platforms: Vec<i64> = all("platform_ids")
                    .iter()
                    .filter_map(|p| p.parse().ok())
                    .collect();
                let mut items: Vec<Value> = s
                    .roms
                    .values()
                    .filter(|r| {
                        platforms.is_empty()
                            || platforms.contains(&r["platform_id"].as_i64().unwrap())
                    })
                    .filter(|r| newer(r))
                    .filter(|r| {
                        get("last_played").as_deref() != Some("true")
                            || r["rom_user"]["last_played"].is_string()
                    })
                    .cloned()
                    .collect();
                if get("order_by").as_deref() == Some("last_played") {
                    items.sort_by_key(|r| {
                        std::cmp::Reverse(
                            r["rom_user"]["last_played"]
                                .as_str()
                                .unwrap_or("")
                                .to_owned(),
                        )
                    });
                }
                let with_files = get("with_files").as_deref() == Some("true");
                let strip = |mut r: Value| {
                    if !with_files {
                        r["files"] = json!([]);
                    }
                    r
                };
                let rom_ids: Vec<i64> = all("rom_ids")
                    .iter()
                    .filter_map(|p| p.parse().ok())
                    .collect();
                let supports_ids = s.version.starts_with("5.5");
                if !rom_ids.is_empty() && supports_ids {
                    let picked: Vec<Value> = rom_ids
                        .iter()
                        .filter_map(|id| s.roms.get(id).cloned())
                        .map(strip)
                        .collect();
                    return ok(json!({"items": picked}));
                }
                let total = items.len();
                if get("with_rom_id_index").as_deref() == Some("true") {
                    let index: Vec<i64> = items.iter().map(|r| r["id"].as_i64().unwrap()).collect();
                    let first: Vec<Value> = items.into_iter().take(1).map(strip).collect();
                    return ok(json!({"items": first, "total": total, "rom_id_index": index}));
                }
                let offset: usize = get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
                let limit: usize = get("limit").and_then(|v| v.parse().ok()).unwrap_or(50);
                let page: Vec<Value> = items
                    .into_iter()
                    .skip(offset)
                    .take(limit)
                    .map(strip)
                    .collect();
                ok(json!({"items": page, "total": total, "offset": offset, "limit": limit}))
            }
            _ => ResponseTemplate::new(404)
                .set_body_json(json!({"detail": format!("fake: no route for {method} {path}")})),
        }
    }
}
