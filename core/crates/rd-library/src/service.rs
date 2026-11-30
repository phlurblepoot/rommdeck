//! [`LibraryService`]: keeps the mirror in step with the RomM server
//! (design 02 §2.4) and sends favourites (§2.9).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, anyhow};
use chrono::{DateTime, Duration, Utc};
use rd_media::MediaCache;
use rd_model::{CollectionId, GameId, PlatformId, ServerId};
use rd_romm::{
    Collection, NewCollection, Rom, RomFilter, RommClient, RommError, ServerInfo, SortDir,
};
use rusqlite::{Connection, params};

use crate::intents::{self, FavoriteIntent};
use crate::mirror::{self, Change, RemovalPlan};
use crate::{Db, SyncProgress, SyncReport, now};

/// Overlap subtracted from a watermark before asking for changes, to
/// tolerate clock skew between server processes.
const OVERLAP_HOURS: i64 = 1;
/// How many recently played games are refreshed on every refresh.
const RECENTLY_PLAYED: u64 = 200;
/// Batch size for id hydration and paging.
const BATCH: usize = 500;
/// At most this many games missing from the mirror are fetched per run.
const MAX_CATCH_UP: usize = 2_000;
/// Name of the favourites collection RommDeck creates when there is none.
const FAVORITES_NAME: &str = "Favourites";

type Progress<'a> = &'a (dyn Fn(SyncProgress) + Send + Sync);

/// Keeps the local mirror of one RomM server up to date.
///
/// Syncs and refreshes never run at once (a second call waits for the first).
/// Errors from RomM come back as `anyhow::Error` wrapping
/// [`rd_romm::RommError`], so callers can `downcast_ref` to tell "offline"
/// from "reconnect".
pub struct LibraryService {
    db: Db,
    client: Arc<RommClient>,
    server: ServerId,
    media: Arc<MediaCache>,
    sync_lock: tokio::sync::Mutex<()>,
    intent_lock: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct FlushOutcome {
    applied: u32,
    /// Intents the server refused for good, with the reason.
    dropped: HashMap<i64, String>,
}

impl LibraryService {
    pub fn new(
        db: Db,
        client: Arc<RommClient>,
        server_id: ServerId,
        media: Arc<MediaCache>,
    ) -> Self {
        Self {
            db,
            client,
            server: server_id,
            media,
            sync_lock: tokio::sync::Mutex::new(()),
            intent_lock: tokio::sync::Mutex::new(()),
        }
    }

    pub fn server_id(&self) -> ServerId {
        self.server
    }

    pub fn client(&self) -> &Arc<RommClient> {
        &self.client
    }

    pub fn media(&self) -> &Arc<MediaCache> {
        &self.media
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    /// True until a full sync has completed for this server.
    pub fn needs_full_sync(&self) -> anyhow::Result<bool> {
        let conn = self.lock_db()?;
        let done: Option<Option<String>> = conn
            .query_row(
                "SELECT last_full_sync_at FROM server WHERE id = ?1",
                params![self.server.0],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                e => Err(e),
            })?;
        Ok(done.flatten().is_none())
    }

    /// First sync, or a forced full re-sync (design 02 §2.4 "First sync").
    ///
    /// Platforms first, then each platform's games, smallest platform first,
    /// so the UI fills in quickly; then collections, removals (with the
    /// safety rules) and firmware. Watermarks are recorded only when the
    /// whole sync succeeded, so an interrupted first sync starts over.
    pub async fn full_sync(&self, progress: Progress<'_>) -> anyhow::Result<SyncReport> {
        let _guard = self.sync_lock.lock().await;
        self.full_sync_locked(progress).await
    }

    /// Delta refresh: `updated_after` with a 1 h overlap, removals with the
    /// safety rules, per-user data, firmware (design 02 §2.4). Runs a full
    /// sync instead when none has completed yet.
    pub async fn refresh(&self, progress: Progress<'_>) -> anyhow::Result<SyncReport> {
        let _guard = self.sync_lock.lock().await;
        if self.needs_full_sync()? {
            return self.full_sync_locked(progress).await;
        }
        let info = self.heartbeat().await?;
        tracing::debug!(version = %info.version_string, "library refresh");
        let mut report = SyncReport::default();
        let server = self.server;

        // Platforms.
        progress(phase("Platforms"));
        let (wm_platforms, wm_roms, wm_collections, wm_smart) = self
            .with_db(move |conn| {
                Ok((
                    mirror::watermark(conn, server, mirror::WM_PLATFORMS)?,
                    mirror::watermark(conn, server, mirror::WM_ROMS)?,
                    mirror::watermark(conn, server, mirror::WM_COLLECTIONS)?,
                    mirror::watermark(conn, server, mirror::WM_SMART_COLLECTIONS)?,
                ))
            })
            .await?;
        let platforms = self.client.platforms(overlap(wm_platforms)).await?;
        let newest = mirror::max_ts(platforms.iter().map(|p| &p.updated_at));
        report.platforms = self
            .with_db(move |conn| {
                let tx = conn.transaction()?;
                let mut changed = 0;
                for p in &platforms {
                    let change = mirror::upsert_platform(&tx, server, p)?;
                    if change != Change::Unchanged && p.rom_count > 0 {
                        changed += 1;
                    }
                }
                mirror::bump_watermark(&tx, server, mirror::WM_PLATFORMS, newest)?;
                tx.commit()?;
                Ok(changed)
            })
            .await?;

        // Games changed since the watermark (id list, then hydrate).
        let mut fetcher = self.client.fetch_roms(RomFilter {
            updated_after: overlap(wm_roms),
            ..RomFilter::default()
        });
        let mut newest_rom = None;
        let mut done = 0;
        progress(phase("Games"));
        while let Some(batch) = fetcher.next_batch().await? {
            done += batch.len() as u32;
            newest_rom = newest_rom.max(mirror::max_ts(batch.iter().map(|r| &r.updated_at)));
            let (added, updated) = self.store_roms(batch, true).await?;
            report.games_added += added;
            report.games_updated += updated;
            progress(SyncProgress {
                done,
                total: fetcher.total().unwrap_or(0) as u32,
                label: "Games".into(),
            });
        }
        self.with_db(move |conn| {
            mirror::bump_watermark(conn, server, mirror::WM_ROMS, newest_rom)?;
            Ok(())
        })
        .await?;

        progress(phase("Collections"));
        self.sync_collections(overlap(wm_collections), overlap(wm_smart))
            .await?;

        progress(phase("Removals"));
        self.removal_pass(&mut report, false).await?;

        progress(phase("Your data"));
        self.user_data_pass().await?;

        progress(phase("Firmware"));
        if self.job_due(mirror::JOB_FIRMWARE).await? {
            self.sync_firmware().await?;
        }

        self.with_db(move |conn| {
            conn.execute(
                "UPDATE server SET last_refresh_at = ?2 WHERE id = ?1",
                params![server.0, now()],
            )?;
            Ok(())
        })
        .await?;
        progress(phase("Done"));
        Ok(report)
    }

    /// Apply the removals a sync held back because more than 20% of the
    /// library would vanish (after the user agreed). The server's lists are
    /// fetched again, so only what is still missing is removed.
    pub async fn confirm_removals(&self) -> anyhow::Result<SyncReport> {
        let _guard = self.sync_lock.lock().await;
        let mut report = SyncReport::default();
        self.removal_pass(&mut report, true).await?;
        Ok(report)
    }

    /// Fetch and cache `GET /api/roms/{id}` into `game_detail_cache`; returns
    /// the raw JSON. The game's mirror row is refreshed from it too.
    pub async fn fetch_detail(&self, game: GameId) -> anyhow::Result<serde_json::Value> {
        let detail = self.client.rom_detail(game).await?;
        let raw = detail.raw;
        let rom = detail.rom;
        let json = serde_json::to_string(&raw)?;
        let server = self.server;
        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO game_detail_cache (server_id, game_id, json, fetched_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (server_id, game_id) DO UPDATE SET json = excluded.json, fetched_at = excluded.fetched_at",
                params![server.0, game.0, json, now()],
            )?;
            mirror::upsert_game(&tx, server, &rom, !rom.files.is_empty())?;
            tx.commit()?;
            Ok(())
        })
        .await?;
        Ok(raw)
    }

    /// Favourite on/off: updates the mirror immediately and the server
    /// through the favourites collection (created if missing). Offline (or a
    /// server error worth retrying) → the change waits as a `pending_intent`
    /// and this returns `Ok`. If the server refuses the change for good (for
    /// example the game is gone), the mirror is put back and this fails.
    pub async fn set_favorite(&self, game: GameId, favorite: bool) -> anyhow::Result<()> {
        let server = self.server;
        let intent = FavoriteIntent {
            game_id: game.0,
            favorite,
        };
        let id = self
            .with_db(move |conn| {
                let tx = conn.transaction()?;
                let id = intents::record_favorite(&tx, server, intent)?;
                tx.commit()?;
                Ok(id)
            })
            .await?;
        let outcome = self.flush().await?;
        match outcome.dropped.get(&id) {
            Some(reason) => Err(anyhow!("the server refused the favourite change: {reason}")),
            None => Ok(()),
        }
    }

    /// Replay pending intents (call on reconnect). Returns how many were
    /// sent. Stops at the first one that fails because the server is
    /// unreachable (they stay queued); ones the server refuses for good are
    /// dropped and their mirror change is undone.
    pub async fn flush_intents(&self) -> anyhow::Result<u32> {
        Ok(self.flush().await?.applied)
    }

    // ---- sync steps -------------------------------------------------------------

    async fn full_sync_locked(&self, progress: Progress<'_>) -> anyhow::Result<SyncReport> {
        self.heartbeat().await?;
        let server = self.server;
        let mut report = SyncReport {
            full: true,
            ..SyncReport::default()
        };

        progress(phase("Platforms"));
        let platforms = self.client.platforms(None).await?;
        let newest_platform = mirror::max_ts(platforms.iter().map(|p| &p.updated_at));
        let mut order: Vec<(PlatformId, i64, String)> = platforms
            .iter()
            .filter(|p| p.rom_count > 0)
            .map(|p| (p.id, p.rom_count, p.label().to_owned()))
            .collect();
        order.sort_by_key(|(id, count, _)| (*count, id.0));
        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            for p in &platforms {
                mirror::upsert_platform(&tx, server, p)?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
        report.platforms = order.len() as u32;

        let mut total: u32 = order.iter().map(|(_, n, _)| (*n).max(0) as u32).sum();
        let mut done = 0;
        let mut newest_rom = None;
        for (platform, _, label) in &order {
            progress(SyncProgress {
                done,
                total,
                label: label.clone(),
            });
            let mut fetcher = self.client.fetch_roms(RomFilter::platform(*platform));
            while let Some(batch) = fetcher.next_batch().await? {
                done += batch.len() as u32;
                total = total.max(done);
                newest_rom = newest_rom.max(mirror::max_ts(batch.iter().map(|r| &r.updated_at)));
                let (added, updated) = self.store_roms(batch, true).await?;
                report.games_added += added;
                report.games_updated += updated;
                progress(SyncProgress {
                    done,
                    total,
                    label: label.clone(),
                });
            }
        }

        progress(SyncProgress {
            done,
            total,
            label: "Collections".into(),
        });
        self.sync_collections(None, None).await?;

        progress(SyncProgress {
            done,
            total,
            label: "Removals".into(),
        });
        self.removal_pass(&mut report, false).await?;

        progress(SyncProgress {
            done,
            total,
            label: "Firmware".into(),
        });
        self.sync_firmware().await?;

        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            mirror::bump_watermark(&tx, server, mirror::WM_PLATFORMS, newest_platform)?;
            mirror::bump_watermark(&tx, server, mirror::WM_ROMS, newest_rom)?;
            // The full sync carried every game's user data.
            mirror::mark_job(&tx, server, mirror::JOB_USER_DATA)?;
            let when = now();
            tx.execute(
                "UPDATE server SET last_full_sync_at = ?2, last_refresh_at = ?2 WHERE id = ?1",
                params![server.0, when],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await?;
        progress(SyncProgress {
            done: total,
            total,
            label: "Done".into(),
        });
        Ok(report)
    }

    /// Heartbeat, check the version and record it on the server row.
    async fn heartbeat(&self) -> anyhow::Result<ServerInfo> {
        let info = self.client.heartbeat().await?;
        info.ensure_supported()?;
        let server = self.server;
        let version = info.version_string.clone();
        let caps = serde_json::to_string(&info.raw)?;
        self.with_db(move |conn| {
            conn.execute(
                "UPDATE server SET version = ?2, capabilities = ?3 WHERE id = ?1",
                params![server.0, version, caps],
            )?;
            Ok(())
        })
        .await?;
        Ok(info)
    }

    /// Store a batch of ROMs in one transaction. Returns (added, updated).
    async fn store_roms(&self, roms: Vec<Rom>, with_files: bool) -> anyhow::Result<(u32, u32)> {
        let server = self.server;
        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            let (mut added, mut updated) = (0, 0);
            for rom in &roms {
                match mirror::upsert_game(&tx, server, rom, with_files)? {
                    Change::Added => added += 1,
                    Change::Updated => updated += 1,
                    Change::Unchanged => {}
                }
            }
            tx.commit()?;
            Ok((added, updated))
        })
        .await
    }

    /// Regular and smart collections changed after the given times (all of
    /// them for `None`), membership included.
    async fn sync_collections(
        &self,
        regular_after: Option<DateTime<Utc>>,
        smart_after: Option<DateTime<Utc>>,
    ) -> anyhow::Result<()> {
        let regular = self.client.collections(regular_after).await?;
        let smart = self.client.smart_collections(smart_after).await?;
        self.store_collections(regular, smart).await
    }

    async fn store_collections(
        &self,
        regular: Vec<Collection>,
        smart: Vec<Collection>,
    ) -> anyhow::Result<()> {
        let server = self.server;
        let newest_regular = mirror::max_ts(regular.iter().map(|c| &c.updated_at));
        let newest_smart = mirror::max_ts(smart.iter().map(|c| &c.updated_at));
        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            for c in regular.iter().chain(&smart) {
                mirror::upsert_collection(&tx, server, c)?;
            }
            intents::overlay(&tx, server)?;
            mirror::bump_watermark(&tx, server, mirror::WM_COLLECTIONS, newest_regular)?;
            mirror::bump_watermark(&tx, server, mirror::WM_SMART_COLLECTIONS, newest_smart)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Diff the server's identifier lists against the mirror (design 02 §2.4
    /// step 3). If any list cannot be fetched, nothing is removed. More than
    /// 20% of the library vanishing at once is held back for the user to
    /// confirm. Items the server lists but the mirror lacks (or marked
    /// removed) are fetched again, so a mistaken removal heals itself.
    async fn removal_pass(&self, report: &mut SyncReport, allow_mass: bool) -> anyhow::Result<()> {
        let (roms, platforms, regular, smart) = tokio::join!(
            self.client.rom_identifiers(),
            self.client.platform_identifiers(),
            self.client.collection_identifiers(),
            self.client.smart_collection_identifiers(),
        );
        let (Ok(roms), Ok(platforms), Ok(regular), Ok(smart)) = (roms, platforms, regular, smart)
        else {
            tracing::warn!("an identifiers call failed; no removals this round");
            report.removals_skipped = true;
            return Ok(());
        };
        let roms: HashSet<i64> = roms.into_iter().map(|g| g.0).collect();
        let platforms: HashSet<i64> = platforms.into_iter().map(|p| p.0).collect();
        let regular: HashSet<i64> = regular.into_iter().map(|c| c.0).collect();
        let smart: HashSet<i64> = smart.into_iter().map(|c| c.0).collect();
        let server = self.server;

        let (removed, held, mut missing_games, missing_platforms, missing_collections) = self
            .with_db(move |conn| {
                let tx = conn.transaction()?;
                let live = mirror::live_game_ids(&tx, server)?;
                let (removed, held) = match mirror::plan_removals(&live, &roms, allow_mass) {
                    RemovalPlan::Nothing => (0, 0),
                    RemovalPlan::Apply(ids) => (mirror::mark_games_removed(&tx, server, &ids)?, 0),
                    RemovalPlan::Hold(ids) => (0, ids.len() as u32),
                };
                // A platform goes only once none of its games is left.
                let gone: HashSet<i64> = live_platform_ids(&tx, server)?
                    .into_iter()
                    .filter(|id| !platforms.contains(id))
                    .collect();
                let still_used = platforms_with_live_games(&tx, server)?;
                let keep: HashSet<i64> = platforms
                    .iter()
                    .copied()
                    .chain(gone.iter().copied().filter(|id| still_used.contains(id)))
                    .collect();
                mirror::mark_platforms_removed(&tx, server, &keep)?;
                mirror::mark_collections_removed(&tx, server, mirror::KIND_REGULAR, &regular)?;
                mirror::mark_collections_removed(&tx, server, mirror::KIND_SMART, &smart)?;

                let live = mirror::live_game_ids(&tx, server)?;
                let mut missing_games: Vec<i64> = roms
                    .iter()
                    .copied()
                    .filter(|id| !live.contains(id))
                    .collect();
                missing_games.sort_unstable();
                let live_platforms = live_platform_ids(&tx, server)?;
                let missing_platforms = platforms.iter().any(|id| !live_platforms.contains(id));
                let live_regular = live_collection_ids(&tx, server, mirror::KIND_REGULAR)?;
                let live_smart = live_collection_ids(&tx, server, mirror::KIND_SMART)?;
                let missing_collections = regular.iter().any(|id| !live_regular.contains(id))
                    || smart.iter().any(|id| !live_smart.contains(id));
                tx.commit()?;
                Ok((
                    removed,
                    held,
                    missing_games,
                    missing_platforms,
                    missing_collections,
                ))
            })
            .await?;
        report.games_removed += removed;
        report.removals_held = held;

        // Catch up on what the server lists but the mirror lacks.
        if missing_platforms {
            let all = self.client.platforms(None).await?;
            self.with_db(move |conn| {
                let tx = conn.transaction()?;
                let live = live_platform_ids(&tx, server)?;
                for p in all.iter().filter(|p| !live.contains(&p.id.0)) {
                    mirror::upsert_platform(&tx, server, p)?;
                }
                tx.commit()?;
                Ok(())
            })
            .await?;
        }
        if !missing_games.is_empty() {
            if missing_games.len() > MAX_CATCH_UP {
                tracing::info!(
                    missing = missing_games.len(),
                    "many games missing from the mirror; catching up in parts"
                );
                missing_games.truncate(MAX_CATCH_UP);
            }
            for chunk in missing_games.chunks(BATCH) {
                let ids: Vec<GameId> = chunk.iter().copied().map(GameId).collect();
                let roms = self.client.roms_by_ids(&ids).await?;
                let (added, updated) = self.store_roms(roms, true).await?;
                report.games_added += added;
                report.games_updated += updated;
            }
        }
        if missing_collections {
            self.sync_collections(None, None).await?;
        }
        Ok(())
    }

    /// Per-user data (design 02 §2.4 step 4): it does not bump a game's
    /// `updated_at`, so the 200 most recently played games, every installed
    /// and favourite game and, once a day, the whole library get their own
    /// passes.
    async fn user_data_pass(&self) -> anyhow::Result<()> {
        let server = self.server;
        let recent = self.client.recently_played(RECENTLY_PLAYED).await?;
        let ids = self
            .with_db(move |conn| {
                let tx = conn.transaction()?;
                store_users(&tx, server, &recent)?;
                let ids = installed_and_favorite_ids(&tx, server)?;
                tx.commit()?;
                Ok(ids)
            })
            .await?;
        for chunk in ids.chunks(BATCH) {
            let ids: Vec<GameId> = chunk.iter().copied().map(GameId).collect();
            let roms = self.client.roms_by_ids(&ids).await?;
            self.with_db(move |conn| Ok(store_users(conn, server, &roms)?))
                .await?;
        }

        if self.job_due(mirror::JOB_USER_DATA).await? {
            let filter = RomFilter {
                order_by: Some("id".into()),
                order_dir: SortDir::Asc,
                ..RomFilter::default()
            };
            let mut offset = 0;
            loop {
                let page = self
                    .client
                    .roms_page(&filter, offset, BATCH as u64, false)
                    .await?;
                let got = page.items.len();
                offset += got as u64;
                self.with_db(move |conn| {
                    let tx = conn.transaction()?;
                    store_users(&tx, server, &page.items)?;
                    tx.commit()?;
                    Ok(())
                })
                .await?;
                if got < BATCH {
                    break;
                }
            }
            self.with_db(move |conn| Ok(mirror::mark_job(conn, server, mirror::JOB_USER_DATA)?))
                .await?;
        }
        Ok(())
    }

    /// `GET /firmware` (no `updated_after`; the list is small).
    async fn sync_firmware(&self) -> anyhow::Result<()> {
        let list = self.client.firmware(None).await?;
        let server = self.server;
        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            mirror::replace_firmware(&tx, server, &list)?;
            mirror::mark_job(&tx, server, mirror::JOB_FIRMWARE)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    async fn job_due(&self, job: &'static str) -> anyhow::Result<bool> {
        let server = self.server;
        let last = self
            .with_db(move |conn| Ok(mirror::job_last_run(conn, server, job)?))
            .await?;
        Ok(last.is_none_or(|t| Utc::now() - t >= Duration::hours(24)))
    }

    // ---- favourites ------------------------------------------------------------

    async fn flush(&self) -> anyhow::Result<FlushOutcome> {
        let _guard = self.intent_lock.lock().await;
        let server = self.server;
        let pending = self
            .with_db(move |conn| Ok(intents::pending(conn, server)?))
            .await?;
        let mut outcome = FlushOutcome::default();
        for intent in pending {
            let id = intent.id;
            match self.apply_favorite(intent.favorite).await {
                Ok(()) => {
                    self.with_db(move |conn| Ok(intents::delete(conn, id)?))
                        .await?;
                    outcome.applied += 1;
                }
                Err(e) if is_transient(&e) => {
                    let message = format!("{e:#}");
                    tracing::debug!(error = %message, "favourites wait for the server");
                    self.with_db(move |conn| Ok(intents::note_failure(conn, id, &message)?))
                        .await?;
                    break;
                }
                Err(e) => {
                    let message = format!("{e:#}");
                    tracing::warn!(error = %message, "the server refused a favourite change");
                    let fav = intent.favorite;
                    self.with_db(move |conn| {
                        let tx = conn.transaction()?;
                        intents::delete(&tx, id)?;
                        mirror::set_local_favorite(&tx, server, fav.game_id, !fav.favorite)?;
                        intents::overlay(&tx, server)?;
                        tx.commit()?;
                        Ok(())
                    })
                    .await?;
                    outcome.dropped.insert(id, message);
                }
            }
        }
        Ok(outcome)
    }

    async fn apply_favorite(&self, intent: FavoriteIntent) -> anyhow::Result<()> {
        let collection = self.ensure_favorites_collection().await?;
        let games = [GameId(intent.game_id)];
        let updated = if intent.favorite {
            self.client
                .add_roms_to_collection(collection, &games)
                .await?
        } else {
            self.client
                .remove_roms_from_collection(collection, &games)
                .await?
        };
        let server = self.server;
        self.with_db(move |conn| {
            let tx = conn.transaction()?;
            mirror::upsert_collection(&tx, server, &updated)?;
            intents::overlay(&tx, server)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// The server's favourites collection: from the mirror, else from the
    /// server's list, else created.
    async fn ensure_favorites_collection(&self) -> anyhow::Result<CollectionId> {
        let server = self.server;
        let (known, user) = self
            .with_db(move |conn| {
                let known = mirror::favorite_collection_ids(conn, server)?
                    .into_iter()
                    .find(|id| *id != mirror::LOCAL_FAVORITES_ID);
                Ok((known, mirror::server_user(conn, server)?))
            })
            .await?;
        if let Some(id) = known {
            return Ok(CollectionId(id));
        }
        let mut list = self.client.collections(None).await?;
        let own = |c: &Collection| match (&user, c.user_id, &c.owner_username) {
            ((_, Some(me)), Some(owner), _) => *me == owner,
            ((Some(me), _), _, Some(owner)) => me == owner,
            _ => true,
        };
        let id = match list.iter().find(|c| c.is_favorite && !c.is_smart && own(c)) {
            Some(c) => c.id,
            None => {
                let created = self
                    .client
                    .create_collection(&NewCollection {
                        name: FAVORITES_NAME.into(),
                        description: String::new(),
                        is_public: false,
                        is_favorite: true,
                    })
                    .await?;
                let id = created.id;
                list.push(created);
                id
            }
        };
        self.store_collections(list, Vec::new()).await?;
        Ok(id)
    }

    // ---- database plumbing -------------------------------------------------------

    fn lock_db(&self) -> anyhow::Result<std::sync::MutexGuard<'_, Connection>> {
        self.db
            .lock()
            .map_err(|_| anyhow!("the database lock is poisoned"))
    }

    /// Run database work on the blocking pool.
    async fn with_db<T, F>(&self, f: F) -> anyhow::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> anyhow::Result<T> + Send + 'static,
    {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = db
                .lock()
                .map_err(|_| anyhow!("the database lock is poisoned"))?;
            f(&mut conn)
        })
        .await
        .context("database task failed")?
    }
}

fn phase(label: &str) -> SyncProgress {
    SyncProgress {
        done: 0,
        total: 0,
        label: label.into(),
    }
}

fn overlap(watermark: Option<DateTime<Utc>>) -> Option<DateTime<Utc>> {
    watermark.map(|w| w - Duration::hours(OVERLAP_HOURS))
}

/// Errors after which an intent should wait and be retried: offline,
/// timeouts, 5xx, rate limiting, and 401 (the user must reconnect first).
fn is_transient(e: &anyhow::Error) -> bool {
    match e.downcast_ref::<RommError>() {
        Some(r) => r.is_retryable() || r.is_unauthorized(),
        // Local trouble (the database): keep the intent.
        None => true,
    }
}

fn store_users(conn: &Connection, server: ServerId, roms: &[Rom]) -> rusqlite::Result<()> {
    for rom in roms {
        if let Some(user) = rom.rom_user.as_ref().filter(|u| !u.is_placeholder()) {
            mirror::upsert_game_user(conn, server, rom.id.0, user)?;
        }
    }
    Ok(())
}

fn installed_and_favorite_ids(conn: &Connection, server: ServerId) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT game_id FROM install WHERE server_id = ?1 AND state != 'not_installed'
         UNION
         SELECT cg.game_id FROM collection_game cg
           JOIN collection c ON c.server_id = cg.server_id AND c.kind = cg.kind AND c.id = cg.collection_id
         WHERE cg.server_id = ?1 AND {}
         ORDER BY 1",
        mirror::OWN_FAVORITES
    ))?;
    stmt.query_map(params![server.0], |r| r.get(0))?.collect()
}

fn live_platform_ids(conn: &Connection, server: ServerId) -> rusqlite::Result<HashSet<i64>> {
    let mut stmt =
        conn.prepare_cached("SELECT id FROM platform WHERE server_id = ?1 AND removed_at IS NULL")?;
    stmt.query_map(params![server.0], |r| r.get(0))?.collect()
}

fn platforms_with_live_games(
    conn: &Connection,
    server: ServerId,
) -> rusqlite::Result<HashSet<i64>> {
    let mut stmt = conn.prepare_cached(
        "SELECT DISTINCT platform_id FROM game WHERE server_id = ?1 AND removed_at IS NULL",
    )?;
    stmt.query_map(params![server.0], |r| r.get(0))?.collect()
}

fn live_collection_ids(
    conn: &Connection,
    server: ServerId,
    kind: &str,
) -> rusqlite::Result<HashSet<i64>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id FROM collection WHERE server_id = ?1 AND kind = ?2 AND removed_at IS NULL AND id > 0",
    )?;
    stmt.query_map(params![server.0, kind], |r| r.get(0))?
        .collect()
}
