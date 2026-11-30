//! Artwork fetching, decoding, resizing and the on-disk thumbnail cache
//! (design 02 §2.7).
//!
//! [`MediaCache`] turns a RomM media path (`path_cover_small`,
//! `merged_screenshots[]`, a provider path or an absolute cover URL) into a
//! local thumbnail file:
//!
//! 1. fetch it (nginx serves artwork without auth; see `fetch.rs`), at most
//!    six at a time;
//! 2. decode, resize to the requested width and encode on the blocking pool;
//! 3. store it content-addressed under `<dir>/thumbs/`, keyed by the path
//!    (which carries RomM's `?ts=` cache buster) and the width, as lossless
//!    WebP (PNG when WebP cannot encode it);
//! 4. remember its dominant colour for placeholders and tinting.
//!
//! The cache is an LRU bounded by `cap_bytes`: a file's modification time is
//! its last use (refreshed at most hourly when it is read), and
//! [`MediaCache::evict_to_cap`] deletes the least recently used files. It also
//! runs by itself whenever a twentieth of the cap has been written.

mod fetch;
pub mod process;

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use anyhow::Context;
use futures::StreamExt;
use rd_romm::RommClient;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

pub use fetch::MAX_IMAGE_BYTES;
pub use process::{ThumbFormat, argb, dominant_color};

/// Thumbnails fetched and decoded at once.
pub const MAX_CONCURRENT: usize = 6;

/// A cached file is "touched" on read at most this often.
const TOUCH_INTERVAL: Duration = Duration::from_secs(3600);

/// Leftover temporary files older than this are removed by eviction.
const STALE_TMP: Duration = Duration::from_secs(3600);

const COLORS_FILE: &str = "colors.log";

/// The thumbnail cache. Share it behind an `Arc`.
pub struct MediaCache {
    dir: PathBuf,
    client: Arc<RommClient>,
    cap_bytes: u64,
    fetcher: OnceLock<Result<fetch::Fetcher, String>>,
    permits: Semaphore,
    colors: Mutex<Option<HashMap<String, u32>>>,
    written_since_evict: AtomicU64,
    tmp_counter: AtomicU64,
}

impl std::fmt::Debug for MediaCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaCache")
            .field("dir", &self.dir)
            .field("cap_bytes", &self.cap_bytes)
            .finish_non_exhaustive()
    }
}

impl MediaCache {
    /// A cache in `dir` (created on first write) for artwork of `client`'s
    /// server, holding at most `cap_bytes` of thumbnails.
    pub fn new(dir: PathBuf, client: Arc<RommClient>, cap_bytes: u64) -> Self {
        Self {
            dir,
            client,
            cap_bytes,
            fetcher: OnceLock::new(),
            permits: Semaphore::new(MAX_CONCURRENT),
            colors: Mutex::new(None),
            written_since_evict: AtomicU64::new(0),
            tmp_counter: AtomicU64::new(0),
        }
    }

    /// The cache folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The size cap in bytes.
    pub fn cap_bytes(&self) -> u64 {
        self.cap_bytes
    }

    /// The URL a media path is fetched from (for example to show an image
    /// directly while its thumbnail is being made).
    pub fn url_for(&self, server_path: &str) -> anyhow::Result<reqwest::Url> {
        self.fetcher()?.url_for(server_path)
    }

    /// Local file path of a cached thumbnail for a server cover/screenshot
    /// path, if already cached. Marks it as recently used.
    pub fn cached(&self, server_path: &str, width: u32) -> Option<PathBuf> {
        let key = thumb_key(server_path, width);
        [ThumbFormat::WebP, ThumbFormat::Png]
            .into_iter()
            .map(|f| self.thumb_path(&key, f))
            .find(|p| p.is_file())
            .inspect(|p| touch(p))
    }

    /// Fetch (nginx-served, no auth), decode, resize to `width`, store;
    /// returns the path. At most six run at once.
    pub async fn thumbnail(&self, server_path: &str, width: u32) -> anyhow::Result<PathBuf> {
        if let Some(path) = self.cached(server_path, width) {
            return Ok(path);
        }
        let _permit = self
            .permits
            .acquire()
            .await
            .context("the media cache is shutting down")?;
        // Another task may have made it while this one waited.
        if let Some(path) = self.cached(server_path, width) {
            return Ok(path);
        }
        let bytes = self.fetcher()?.fetch(server_path, MAX_IMAGE_BYTES).await?;
        let key = thumb_key(server_path, width);
        let dir = self.dir.join("thumbs").join(&key[..2]);
        let tmp_id = self.tmp_counter.fetch_add(1, Ordering::Relaxed);
        let (path, thumb) = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
            let thumb = process::make_thumbnail(&bytes, width)?;
            std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
            let path = dir.join(format!("{key}.{}", thumb.format.extension()));
            let tmp = dir.join(format!(
                "{key}.{}.tmp{}-{tmp_id}",
                thumb.format.extension(),
                std::process::id()
            ));
            std::fs::write(&tmp, &thumb.bytes)
                .with_context(|| format!("writing {}", tmp.display()))?;
            std::fs::rename(&tmp, &path).inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })?;
            Ok((path, thumb))
        })
        .await
        .context("thumbnail task failed")??;
        self.remember_color(server_path, thumb.color);
        let len = thumb.bytes.len() as u64;
        let written = self.written_since_evict.fetch_add(len, Ordering::Relaxed) + len;
        if written > (self.cap_bytes / 20).clamp(64 << 10, 64 << 20) {
            self.written_since_evict.store(0, Ordering::Relaxed);
            if let Err(e) = self.evict_to_cap() {
                tracing::warn!(error = %e, "media cache eviction failed");
            }
        }
        Ok(path)
    }

    /// Dominant colour (ARGB) of a cached image, computed once and remembered.
    pub fn color(&self, server_path: &str) -> Option<u32> {
        let mut guard = self.colors.lock().ok()?;
        let map = guard.get_or_insert_with(|| load_colors(&self.dir.join(COLORS_FILE)));
        map.get(&color_key(server_path)).copied()
    }

    /// Background prefetch of many paths at one width (best effort: failures
    /// are logged and skipped).
    pub async fn prefetch(&self, server_paths: Vec<String>, width: u32) {
        futures::stream::iter(server_paths)
            .map(|p| async move {
                if let Err(e) = self.thumbnail(&p, width).await {
                    tracing::debug!(error = %e, "artwork prefetch skipped a path");
                }
            })
            .buffer_unordered(MAX_CONCURRENT)
            .for_each(|()| async {})
            .await;
    }

    /// Total size of the cached thumbnails in bytes.
    pub fn usage_bytes(&self) -> anyhow::Result<u64> {
        Ok(self.entries()?.iter().map(|e| e.size).sum())
    }

    /// Delete the least recently used thumbnails until the cache fits its
    /// cap. Returns the bytes freed. Stale temporary files go too.
    pub fn evict_to_cap(&self) -> anyhow::Result<u64> {
        let mut entries = self.entries()?;
        let mut total: u64 = entries.iter().map(|e| e.size).sum();
        if total <= self.cap_bytes {
            return Ok(0);
        }
        entries.sort_by(|a, b| a.used.cmp(&b.used).then_with(|| a.path.cmp(&b.path)));
        let mut freed = 0;
        for e in entries {
            if total <= self.cap_bytes {
                break;
            }
            match std::fs::remove_file(&e.path) {
                Ok(()) => {
                    total -= e.size;
                    freed += e.size;
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => total -= e.size,
                Err(err) => tracing::warn!(error = %err, "could not evict a thumbnail"),
            }
        }
        Ok(freed)
    }

    // ---- internals ----------------------------------------------------------

    fn fetcher(&self) -> anyhow::Result<&fetch::Fetcher> {
        self.fetcher
            .get_or_init(|| fetch::Fetcher::new(&self.client).map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))
    }

    fn thumb_path(&self, key: &str, format: ThumbFormat) -> PathBuf {
        self.dir
            .join("thumbs")
            .join(&key[..2])
            .join(format!("{key}.{}", format.extension()))
    }

    fn remember_color(&self, server_path: &str, color: u32) {
        let Ok(mut guard) = self.colors.lock() else {
            return;
        };
        let file = self.dir.join(COLORS_FILE);
        let map = guard.get_or_insert_with(|| load_colors(&file));
        let key = color_key(server_path);
        if map.get(&key) == Some(&color) {
            return;
        }
        map.insert(key.clone(), color);
        let line = format!("{key} {color:08x}\n");
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)
            .and_then(|mut f| f.write_all(line.as_bytes()));
        if let Err(e) = written {
            tracing::debug!(error = %e, "could not record a placeholder colour");
        }
    }

    /// Every thumbnail file, deleting stale temporary files on the way.
    fn entries(&self) -> anyhow::Result<Vec<Entry>> {
        let root = self.dir.join("thumbs");
        let mut out = Vec::new();
        let shards = match std::fs::read_dir(&root) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(e).with_context(|| format!("reading {}", root.display())),
        };
        let now = SystemTime::now();
        for shard in shards.flatten() {
            let Ok(files) = std::fs::read_dir(shard.path()) else {
                continue;
            };
            for file in files.flatten() {
                let Ok(meta) = file.metadata() else { continue };
                if !meta.is_file() {
                    continue;
                }
                let used = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if file.file_name().to_string_lossy().contains(".tmp") {
                    if now.duration_since(used).unwrap_or_default() > STALE_TMP {
                        let _ = std::fs::remove_file(file.path());
                    }
                    continue;
                }
                out.push(Entry {
                    path: file.path(),
                    size: meta.len(),
                    used,
                });
            }
        }
        Ok(out)
    }
}

struct Entry {
    path: PathBuf,
    size: u64,
    used: SystemTime,
}

/// The cache key of a thumbnail: the media path (with its `?ts=`) and width.
pub fn thumb_key(server_path: &str, width: u32) -> String {
    let digest = Sha256::digest(format!("{}\n{width}", server_path.trim()).as_bytes());
    hex::encode(&digest[..16])
}

fn color_key(server_path: &str) -> String {
    let digest = Sha256::digest(server_path.trim().as_bytes());
    hex::encode(&digest[..16])
}

fn load_colors(file: &Path) -> HashMap<String, u32> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return HashMap::new();
    };
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(' ')?;
            Some((key.to_owned(), u32::from_str_radix(value.trim(), 16).ok()?))
        })
        .collect()
}

/// Mark a file as recently used (its modification time is the LRU clock).
fn touch(path: &Path) {
    let stale = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| SystemTime::now().duration_since(t).unwrap_or_default() > TOUCH_INTERVAL)
        .unwrap_or(false);
    if stale {
        let _ = std::fs::File::options()
            .write(true)
            .open(path)
            .and_then(|f| f.set_modified(SystemTime::now()));
    }
}

#[cfg(test)]
mod tests;
