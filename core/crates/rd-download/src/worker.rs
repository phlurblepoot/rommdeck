//! The workers: claim a game, fetch its files, verify, extract, write the
//! playlist and record the install.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use chrono::Utc;
use futures::StreamExt;
use rd_library::install::{
    GENERATED_FILE_ID, InstalledFile, remove_empty_parents, safe_component, to_db_path,
};
use rd_library::{natural_cmp, roots};
use rd_model::{FileId, InstallState};
use rd_romm::{DownloadRequest, RommError, Validator};
use tokio::io::AsyncWriteExt;

use crate::queue::{self, FileJob, Job, part_len, part_path};
use crate::verify::{self, Verdict};
use crate::{Active, CANCEL, DownloadEvent, Failure, Inner, plan};

/// Failed attempts before a download gives up (being offline never counts).
pub(crate) const MAX_ATTEMPTS: u32 = 5;
/// Attempts before a file that keeps failing verification gives up. Each
/// attempt downloads the whole file again, and a persistent mismatch means the
/// server's checksum disagrees with its file, which retrying will not fix.
pub(crate) const MISMATCH_ATTEMPTS: u32 = 2;
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
const FLUSH_EVERY: Duration = Duration::from_secs(1);
const IDLE_WAIT: Duration = Duration::from_secs(30);
const WRITE_BUFFER: usize = 256 << 10;

/// Why a job stopped early.
#[derive(Debug)]
enum JobError {
    /// Paused, cancelled, uninstalled or shutting down: nothing to record.
    Stopped,
    /// Try again later; `offline` failures never exhaust the attempts.
    Retry { failure: Failure, offline: bool },
    /// The file did not verify: try again, but only [`MISMATCH_ATTEMPTS`] times.
    Mismatch(String),
    /// Give up until the user retries.
    Fatal(Failure),
}

type JobResult<T = ()> = Result<T, JobError>;

fn from_romm(e: RommError) -> JobError {
    if e.is_offline() {
        JobError::Retry {
            failure: Failure::Offline,
            offline: true,
        }
    } else if e.is_retryable() {
        JobError::Retry {
            failure: Failure::Server {
                detail: e.to_string(),
            },
            offline: false,
        }
    } else if e.is_not_found() {
        JobError::Fatal(Failure::NotOnServer)
    } else if e.is_unauthorized() {
        JobError::Fatal(Failure::SignInRefused)
    } else {
        JobError::Fatal(Failure::Server {
            detail: e.to_string(),
        })
    }
}

fn from_io(what: &Path, e: std::io::Error) -> JobError {
    if e.kind() == std::io::ErrorKind::StorageFull {
        JobError::Fatal(Failure::DiskFull)
    } else {
        JobError::Fatal(Failure::WriteFailed {
            detail: format!("{}: {e}", what.display()),
        })
    }
}

fn db_error(e: anyhow::Error) -> JobError {
    JobError::Retry {
        failure: Failure::Other {
            detail: format!("database error: {e:#}"),
        },
        offline: false,
    }
}

/// A worker: runs games one after another until the manager is dropped.
pub(crate) async fn run(inner: Arc<Inner>) {
    loop {
        if inner.shutdown.load(Ordering::SeqCst) {
            return;
        }
        let notified = inner.notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        let claimed = inner.with_db(|conn| Ok(queue::claim_next(conn, inner.server, Utc::now())?));
        match claimed {
            Ok(Some(game)) => run_game(&inner, game).await,
            Ok(None) => {
                let wait = match inner.with_db(|conn| Ok(queue::next_due(conn, inner.server)?)) {
                    Ok(Some(due)) => (due - Utc::now())
                        .to_std()
                        .unwrap_or_default()
                        .saturating_add(Duration::from_millis(20))
                        .min(IDLE_WAIT),
                    _ => IDLE_WAIT,
                };
                tokio::select! {
                    () = &mut notified => {}
                    () = tokio::time::sleep(wait) => {}
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "download queue error");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

async fn run_game(inner: &Arc<Inner>, game: i64) {
    let active = Arc::new(Active::new());
    if let Ok(mut map) = inner.active.lock() {
        map.insert(game, active.clone());
    }
    let job = inner.with_db(|conn| queue::load_job(conn, inner.server, game));
    let result = match &job {
        Ok(job) => run_job(inner, job, &active).await,
        Err(e) => Err(JobError::Fatal(Failure::Other {
            detail: format!("{e:#}"),
        })),
    };
    if let Ok(mut map) = inner.active.lock() {
        map.remove(&game);
    }
    match result {
        Ok(()) => {}
        Err(JobError::Stopped) => {
            // A cancel may race with the last writes: tidy up after it.
            if active.control.load(Ordering::SeqCst) == CANCEL
                && let Ok(job) = &job
            {
                let paths: Vec<PathBuf> = job
                    .files
                    .iter()
                    .flat_map(|f| [part_path(&f.target), f.target.clone()])
                    .collect();
                delete_files(&job.root, &paths);
            }
        }
        Err(JobError::Retry { failure, offline }) => {
            retry(inner, game, failure, offline, MAX_ATTEMPTS)
        }
        Err(JobError::Mismatch(message)) => retry(
            inner,
            game,
            Failure::Checksum { detail: message },
            false,
            MISMATCH_ATTEMPTS,
        ),
        Err(JobError::Fatal(failure)) => fail(inner, game, &failure),
    }
}

fn retry(inner: &Inner, game: i64, failure: Failure, offline: bool, limit: u32) {
    let attempts = match inner.with_db(|conn| Ok(queue::add_attempt(conn, inner.server, game)?)) {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!(error = %e, "could not record a download attempt");
            return;
        }
    };
    if !offline && attempts >= limit {
        // The last verification failure: the UI says the server's checksum
        // may be out of date (rescan the game in RomM), then retry.
        let failure = match failure {
            Failure::Checksum { detail } => Failure::Checksum {
                detail: detail.trim_end_matches("; downloading it again").to_owned(),
            },
            other => other,
        };
        fail(inner, game, &failure);
        return;
    }
    let delay = backoff(inner, attempts, offline);
    tracing::info!(
        game,
        attempts,
        ?delay,
        "download interrupted ({failure}); retrying later"
    );
    let due = Utc::now() + chrono::Duration::from_std(delay).unwrap_or_default();
    let stored = failure.encode();
    match inner.with_db(|conn| Ok(queue::requeue(conn, inner.server, game, due, &stored)?)) {
        Ok(true) => inner.emit(DownloadEvent::StateChanged {
            game_id: game,
            state: InstallState::Queued,
        }),
        Ok(false) => {}
        Err(e) => tracing::warn!(error = %e, "could not requeue a download"),
    }
}

/// Exponential back-off: the base delay doubled per attempt, capped at a
/// minute while offline and five minutes otherwise.
fn backoff(inner: &Inner, attempts: u32, offline: bool) -> Duration {
    let base = Duration::from_millis(inner.retry_base_ms.load(Ordering::Relaxed));
    let cap = if offline {
        Duration::from_secs(60)
    } else {
        Duration::from_secs(300)
    };
    base.saturating_mul(1 << attempts.saturating_sub(1).min(16))
        .min(cap)
}

fn fail(inner: &Inner, game: i64, failure: &Failure) {
    tracing::warn!(game, "download failed: {failure}");
    let stored = failure.encode();
    match inner.with_db(|conn| Ok(queue::fail(conn, inner.server, game, &stored)?)) {
        Ok(true) => {
            inner.emit(DownloadEvent::StateChanged {
                game_id: game,
                state: InstallState::Failed,
            });
            inner.emit(DownloadEvent::Failed {
                game_id: game,
                failure: failure.clone(),
            });
        }
        Ok(false) => {}
        Err(e) => tracing::warn!(error = %e, "could not record a failed download"),
    }
}

/// Delete files a cancelled download wrote, and the folders left empty
/// under the root.
pub(crate) fn delete_files(root: &Path, paths: &[PathBuf]) {
    for p in paths {
        match std::fs::remove_file(p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                tracing::warn!(error = %e, path = %p.display(), "could not delete a download")
            }
        }
    }
    if !root.as_os_str().is_empty() {
        for p in paths {
            remove_empty_parents(p, root);
        }
    }
}

async fn run_job(inner: &Arc<Inner>, job: &Job, active: &Active) -> JobResult {
    let game = job.game;
    let server = inner.server;
    let total = job.total();
    let mut done_bytes: u64 = job.files.iter().filter(|f| f.done).map(|f| f.size).sum();
    active.total.store(total, Ordering::Relaxed);
    active.received.store(done_bytes, Ordering::Relaxed);

    // Free space: what is still to come, plus 10%.
    let remaining: u64 = job
        .files
        .iter()
        .filter(|f| !f.done)
        .map(|f| f.size.saturating_sub(part_len(&part_path(&f.target))))
        .sum();
    let available = roots::free_bytes(&job.root).map_err(|e| {
        JobError::Fatal(Failure::Other {
            detail: format!("{e:#}"),
        })
    })?;
    let needed = plan::space_needed(remaining);
    if needed > available {
        return Err(JobError::Fatal(Failure::NotEnoughSpace {
            needed,
            available,
        }));
    }

    inner.emit(DownloadEvent::StateChanged {
        game_id: game,
        state: InstallState::Downloading,
    });
    inner.emit(DownloadEvent::Progress {
        game_id: game,
        received: done_bytes,
        total,
        bytes_per_sec: active.sample(done_bytes),
    });
    for f in job.files.iter().filter(|f| !f.done) {
        if active.stopped() {
            return Err(JobError::Stopped);
        }
        fetch_file(inner, job, f, active, done_bytes).await?;
        done_bytes += f.size;
    }

    // Verify every file and move it into place.
    let moved = inner
        .with_db(|conn| {
            Ok(queue::transition(
                conn,
                server,
                game,
                &[InstallState::Downloading],
                InstallState::Verifying,
            )?)
        })
        .map_err(db_error)?;
    if !moved || active.stopped() {
        return Err(JobError::Stopped);
    }
    inner.emit(DownloadEvent::StateChanged {
        game_id: game,
        state: InstallState::Verifying,
    });
    for f in job.files.iter().filter(|f| !f.done) {
        let file = f.clone();
        let checked = tokio::task::spawn_blocking(move || verify_and_place(&file))
            .await
            .map_err(|e| {
                JobError::Fatal(Failure::Other {
                    detail: format!("verification task failed: {e}"),
                })
            })?;
        match checked {
            Ok(()) => inner
                .with_db(|conn| Ok(queue::mark_file_done(conn, f.download_id, f.size)?))
                .map_err(db_error)?,
            Err(Mismatch(message)) => {
                inner
                    .with_db(|conn| Ok(queue::reset_file(conn, f.download_id)?))
                    .map_err(db_error)?;
                return Err(JobError::Mismatch(message));
            }
        }
    }

    let mut installed: Vec<InstalledFile> = job
        .files
        .iter()
        .map(|f| InstalledFile {
            file_id: f.file_id,
            rel_path: f.rel_path.clone(),
            size: f.size,
            sha1: f.sha1.clone(),
            verified: true,
        })
        .collect();
    let mut install_rel = job.install_rel.clone();

    // Extract archives the player cannot open.
    let zips: Vec<&FileJob> = job
        .files
        .iter()
        .filter(|f| job.options.extract_archives && plan::is_zip(&f.target))
        .collect();
    if !zips.is_empty() {
        let moved = inner
            .with_db(|conn| {
                Ok(queue::transition(
                    conn,
                    server,
                    game,
                    &[InstallState::Verifying],
                    InstallState::Extracting,
                )?)
            })
            .map_err(db_error)?;
        if !moved || active.stopped() {
            return Err(JobError::Stopped);
        }
        inner.emit(DownloadEvent::StateChanged {
            game_id: game,
            state: InstallState::Extracting,
        });
        let single = job.files.len() == 1;
        for zip in zips {
            let (dest_rel, extracted) = extract(zip).await?;
            installed.retain(|i| i.file_id != zip.file_id);
            installed.extend(extracted.into_iter().map(|(rel, size)| InstalledFile {
                file_id: zip.file_id,
                rel_path: to_db_path(&dest_rel.join(rel)),
                size,
                sha1: None,
                verified: true,
            }));
            if single {
                install_rel = to_db_path(&dest_rel);
            }
        }
    }

    // A playlist for multi-disc games.
    if job.options.make_m3u {
        let folder = job.root.join(&install_rel);
        if folder.is_dir() {
            let rels: Vec<PathBuf> = installed
                .iter()
                .filter_map(|f| {
                    Path::new(&f.rel_path)
                        .strip_prefix(&install_rel)
                        .ok()
                        .map(Path::to_path_buf)
                })
                .collect();
            if let Some(entries) = plan::m3u_entries(&rels) {
                let stem = if job.fs_name_no_ext.is_empty() {
                    folder
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "game".into())
                } else {
                    job.fs_name_no_ext.clone()
                };
                let name = format!("{}.m3u", safe_component(&stem));
                let text = plan::m3u_text(&entries);
                let path = folder.join(&name);
                write_atomically(&path, text.as_bytes()).map_err(|e| from_io(&path, e))?;
                installed.push(InstalledFile {
                    file_id: GENERATED_FILE_ID,
                    rel_path: to_db_path(&Path::new(&install_rel).join(&name)),
                    size: text.len() as u64,
                    sha1: None,
                    verified: false,
                });
            }
        }
    }

    installed.sort_by(|a, b| {
        (a.file_id == GENERATED_FILE_ID)
            .cmp(&(b.file_id == GENERATED_FILE_ID))
            .then_with(|| natural_cmp(&a.rel_path, &b.rel_path))
    });
    let finished = inner
        .with_db(|conn| queue::finish(conn, server, game, &install_rel, &installed))
        .map_err(db_error)?;
    if !finished {
        return Err(JobError::Stopped);
    }
    inner.emit(DownloadEvent::Progress {
        game_id: game,
        received: total,
        total,
        bytes_per_sec: None,
    });
    inner.emit(DownloadEvent::StateChanged {
        game_id: game,
        state: InstallState::Installed,
    });
    inner.emit(DownloadEvent::Installed {
        game_id: game,
        play_when_ready: job.options.play_when_ready,
    });
    Ok(())
}

/// Extract a verified zip into a folder named after it, then delete it.
/// Returns the folder (relative to the root) and the extracted files.
async fn extract(zip: &FileJob) -> JobResult<(PathBuf, Vec<(PathBuf, u64)>)> {
    let archive = zip.target.clone();
    let stem = archive
        .file_stem()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    let dest = archive.with_file_name(&stem);
    let dest_rel = Path::new(&zip.rel_path)
        .parent()
        .unwrap_or(Path::new(""))
        .join(&stem);
    let name = zip.file_name.clone();
    let extracted = tokio::task::spawn_blocking(move || {
        let files = crate::extract::extract_zip(&archive, &dest)?;
        std::fs::remove_file(&archive)?;
        anyhow::Ok(files)
    })
    .await
    .map_err(|e| {
        JobError::Fatal(Failure::ExtractFailed {
            detail: format!("extraction task failed: {e}"),
        })
    })?
    .map_err(|e| {
        JobError::Fatal(Failure::ExtractFailed {
            detail: format!("{name}: {e:#}"),
        })
    })?;
    Ok((dest_rel, extracted))
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = part_path(path);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Fetch one file into its part file, resuming from what is on disk.
async fn fetch_file(
    inner: &Inner,
    job: &Job,
    f: &FileJob,
    active: &Active,
    base: u64,
) -> JobResult {
    let part = part_path(&f.target);
    if let Some(parent) = f.target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| from_io(parent, e))?;
    }
    // Placed by an earlier run that stopped before recording it: verified next.
    if !part.exists() && std::fs::metadata(&f.target).is_ok_and(|m| m.len() == f.size) {
        active.received.store(base + f.size, Ordering::Relaxed);
        return Ok(());
    }
    let mut local = part_len(&part);
    if local > f.size {
        truncate(&part).await?;
        local = 0;
    }
    let validator = validator_of(f.etag.as_deref(), f.last_modified.as_deref());
    let mut discarded = false;
    loop {
        if active.stopped() {
            return Err(JobError::Stopped);
        }
        let request = if local > 0 {
            DownloadRequest::resume(local, validator.clone())
        } else {
            DownloadRequest::full()
        };
        let dl = inner
            .client
            .download_rom_file(FileId(f.file_id), &f.file_name, &request)
            .await
            .map_err(from_romm)?;
        inner
            .with_db(|conn| {
                Ok(queue::record_validator(
                    conn,
                    f.download_id,
                    dl.etag.as_deref(),
                    dl.last_modified.as_deref(),
                )?)
            })
            .map_err(db_error)?;
        let restart = match plan::on_response(dl.kind, dl.total_length, local) {
            plan::Resume::Complete => {
                active.received.store(base + local, Ordering::Relaxed);
                return Ok(());
            }
            plan::Resume::Discard => {
                if discarded {
                    return Err(JobError::Retry {
                        failure: Failure::Interrupted {
                            detail: format!("the server would not send {}", f.file_name),
                        },
                        offline: false,
                    });
                }
                discarded = true;
                truncate(&part).await?;
                local = 0;
                continue;
            }
            plan::Resume::Restart => true,
            plan::Resume::Append => false,
        };
        if dl.total_length.is_some_and(|t| t != f.size) {
            return Err(JobError::Fatal(Failure::ChangedOnServer {
                file: f.file_name.clone(),
            }));
        }
        if restart {
            local = 0;
        }
        let file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(restart)
            .append(!restart)
            .open(&part)
            .await
            .map_err(|e| from_io(&part, e))?;
        let mut writer = tokio::io::BufWriter::with_capacity(WRITE_BUFFER, file);
        let mut stream = dl.into_stream();
        let mut last_flush = Instant::now();
        let mut last_event = Instant::now();
        let mut overflow = false;
        let streamed: JobResult = async {
            while let Some(chunk) = stream.next().await {
                // Any failure mid-body is a broken transfer: resume it later.
                let chunk = chunk.map_err(|e| JobError::Retry {
                    failure: Failure::Interrupted {
                        detail: format!("{}: {e}", f.file_name),
                    },
                    offline: true,
                })?;
                if local + chunk.len() as u64 > f.size {
                    overflow = true;
                    return Err(JobError::Retry {
                        failure: Failure::Interrupted {
                            detail: format!(
                                "the server sent more of {} than expected",
                                f.file_name
                            ),
                        },
                        offline: false,
                    });
                }
                writer
                    .write_all(&chunk)
                    .await
                    .map_err(|e| from_io(&part, e))?;
                local += chunk.len() as u64;
                active.received.store(base + local, Ordering::Relaxed);
                if active.stopped() {
                    return Err(JobError::Stopped);
                }
                if last_event.elapsed() >= PROGRESS_EVERY {
                    last_event = Instant::now();
                    inner.emit(DownloadEvent::Progress {
                        game_id: job.game,
                        received: base + local,
                        total: job.total(),
                        bytes_per_sec: active.sample(base + local),
                    });
                }
                if last_flush.elapsed() >= FLUSH_EVERY {
                    last_flush = Instant::now();
                    writer.flush().await.map_err(|e| from_io(&part, e))?;
                    let still_running = inner
                        .with_db(|conn| Ok(queue::record_progress(conn, f.download_id, local)?))
                        .map_err(db_error)?;
                    if !still_running {
                        return Err(JobError::Stopped);
                    }
                }
            }
            Ok(())
        }
        .await;
        // Keep what arrived, whatever happened.
        let flushed = writer.flush().await;
        let synced = writer.get_ref().sync_data().await;
        if overflow {
            truncate(&part).await?;
        }
        streamed?;
        flushed.map_err(|e| from_io(&part, e))?;
        synced.map_err(|e| from_io(&part, e))?;
        let _ = inner.with_db(|conn| Ok(queue::record_progress(conn, f.download_id, local)?));
        inner.emit(DownloadEvent::Progress {
            game_id: job.game,
            received: base + local,
            total: job.total(),
            bytes_per_sec: active.sample(base + local),
        });
        if local < f.size {
            return Err(JobError::Retry {
                failure: Failure::Interrupted {
                    detail: format!("the transfer of {} stopped early", f.file_name),
                },
                offline: false,
            });
        }
        return Ok(());
    }
}

async fn truncate(part: &Path) -> JobResult {
    match tokio::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(part)
        .await
    {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(from_io(part, e)),
    }
}

/// The `If-Range` validator stored for a file: a strong ETag, else Last-Modified.
fn validator_of(etag: Option<&str>, last_modified: Option<&str>) -> Option<Validator> {
    match etag {
        Some(tag) if !tag.starts_with("W/") => Some(Validator::ETag(tag.to_owned())),
        _ => last_modified.map(|v| Validator::LastModified(v.to_owned())),
    }
}

struct Mismatch(String);

/// Check a downloaded file and rename its part into place.
fn verify_and_place(f: &FileJob) -> Result<(), Mismatch> {
    let part = part_path(&f.target);
    let src = if part.exists() {
        part.clone()
    } else if f.target.exists() {
        f.target.clone()
    } else {
        return Err(Mismatch(format!(
            "{} disappeared before it was checked",
            f.file_name
        )));
    };
    let expected = verify::Expected {
        size: f.size,
        sha1: f.sha1.clone(),
        md5: f.md5.clone(),
        crc: f.crc.clone(),
    };
    let verdict = verify::check(&src, &expected)
        .map_err(|e| Mismatch(format!("could not read {}: {e}", src.display())))?;
    match verdict {
        Verdict::Ok { .. } => {
            if src == part {
                std::fs::rename(&part, &f.target).map_err(|e| {
                    Mismatch(format!("could not move {} into place: {e}", f.file_name))
                })?;
            }
            Ok(())
        }
        Verdict::WrongSize { found } => {
            let _ = std::fs::remove_file(&src);
            Err(Mismatch(format!(
                "{} has {found} bytes, expected {}; downloading it again",
                f.file_name, f.size
            )))
        }
        Verdict::WrongHash { kind } => {
            let _ = std::fs::remove_file(&src);
            Err(Mismatch(format!(
                "{} did not match the server's {kind}; downloading it again",
                f.file_name
            )))
        }
    }
}
