//! Artwork for screens (design 02 §2.7): cached thumbnails for tiles, heroes,
//! screenshots and platform logos, fetched in the background.
//!
//! Queries never wait for artwork. They return what is cached and ask
//! [`Artwork::request`] for the rest; a single background task fetches it
//! (at most [`rd_media::MAX_CONCURRENT`] at once) and emits
//! [`CoreEvent::LibraryChanged`] at most once per [`EMIT_EVERY`] while new
//! art lands, so screens re-query and pick it up. A path that failed is not
//! asked for again before [`RETRY_AFTER`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::stream::FuturesUnordered;
use rd_media::MediaCache;
use tokio::sync::mpsc;

use crate::Shared;
use crate::events::CoreEvent;

/// Width of a cover thumbnail on a tile.
pub const TILE_WIDTH: u32 = 256;
/// Width of the hero art behind a game page.
pub const HERO_WIDTH: u32 = 1280;
/// Width of a screenshot on a game page.
pub const SHOT_WIDTH: u32 = 640;
/// Width of a platform logo.
pub const LOGO_WIDTH: u32 = 256;
/// New art triggers at most one `LibraryChanged` this often.
pub const EMIT_EVERY: Duration = Duration::from_secs(1);
/// A path that failed (or was just asked for) waits this long.
pub const RETRY_AFTER: Duration = Duration::from_secs(300);

type Request = (String, u32);

/// The artwork of one paired server.
pub struct Artwork {
    media: Arc<MediaCache>,
    tx: mpsc::UnboundedSender<Request>,
    rx: Mutex<Option<mpsc::UnboundedReceiver<Request>>>,
    /// When each path was last asked for.
    asked: Mutex<HashMap<Request, Instant>>,
}

impl Artwork {
    pub fn new(media: Arc<MediaCache>) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            media,
            tx,
            rx: Mutex::new(Some(rx)),
            asked: Mutex::new(HashMap::new()),
        }
    }

    /// The cached thumbnail of a media path, if there is one.
    pub fn cached(&self, path: Option<&str>, width: u32) -> Option<PathBuf> {
        self.media.cached(path.filter(|p| !p.is_empty())?, width)
    }

    /// The cached thumbnail, or `None` and a background fetch.
    pub fn get(&self, path: Option<&str>, width: u32) -> Option<PathBuf> {
        let cached = self.cached(path, width);
        if cached.is_none()
            && let Some(p) = path.filter(|p| !p.is_empty())
        {
            self.request([(p.to_owned(), width)]);
        }
        cached
    }

    /// The dominant colour (ARGB) of a cached image.
    pub fn color(&self, path: Option<&str>) -> Option<u32> {
        self.media.color(path.filter(|p| !p.is_empty())?)
    }

    /// Fetch these in the background (skipping ones asked for recently).
    pub fn request(&self, paths: impl IntoIterator<Item = Request>) {
        let Ok(mut asked) = self.asked.lock() else {
            return;
        };
        let now = Instant::now();
        for (path, width) in paths {
            if path.is_empty() || self.media.cached(&path, width).is_some() {
                continue;
            }
            let key = (path, width);
            if asked
                .get(&key)
                .is_some_and(|t| now.duration_since(*t) < RETRY_AFTER)
            {
                continue;
            }
            asked.insert(key.clone(), now);
            let _ = self.tx.send(key);
        }
    }

    /// Start the fetching task (on the core's runtime). Later calls do nothing.
    pub(crate) fn start(&self, shared: &Arc<Shared>) {
        let Some(rx) = self.rx.lock().ok().and_then(|mut r| r.take()) else {
            return;
        };
        tokio::spawn(run(self.media.clone(), rx, Arc::downgrade(shared)));
    }
}

async fn run(
    media: Arc<MediaCache>,
    mut rx: mpsc::UnboundedReceiver<Request>,
    shared: Weak<Shared>,
) {
    let landed = AtomicBool::new(false);
    let mut inflight = FuturesUnordered::new();
    let mut tick = tokio::time::interval(EMIT_EVERY);
    let mut open = true;
    loop {
        tokio::select! {
            next = rx.recv(), if open && inflight.len() < rd_media::MAX_CONCURRENT => match next {
                Some((path, width)) => {
                    let media = media.clone();
                    inflight.push(async move {
                        match media.thumbnail(&path, width).await {
                            Ok(_) => true,
                            Err(e) => {
                                tracing::debug!(%path, error = %format!("{e:#}"), "artwork not fetched");
                                false
                            }
                        }
                    });
                }
                None => open = false,
            },
            Some(ok) = inflight.next(), if !inflight.is_empty() => {
                if ok {
                    landed.store(true, Ordering::Relaxed);
                }
            }
            _ = tick.tick() => {
                let Some(s) = shared.upgrade() else { return };
                if s.is_shut_down() {
                    return;
                }
                if landed.swap(false, Ordering::Relaxed) {
                    s.events.emit(CoreEvent::LibraryChanged);
                }
                if !open && inflight.is_empty() {
                    return;
                }
            }
        }
    }
}

/// A stable, pleasant colour (ARGB) for a name: the placeholder of a tile
/// without art.
pub fn color_for(name: &str) -> u32 {
    let h = name.bytes().fold(2_166_136_261u32, |acc, b| {
        (acc ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    let hue = (h % 360) as f32;
    let (s, l) = (0.55f32, 0.52f32);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f32| ((v + m) * 255.0).round() as u32;
    0xFF00_0000 | (to(r) << 16) | (to(g) << 8) | to(b)
}

/// The folder colour of a platform: a fixed one for well-known platforms,
/// else one derived from the slug.
pub fn platform_color(slug: &str) -> u32 {
    match slug {
        "nes" | "famicom" => 0xFFE5_484D,
        "snes" | "sfam" => 0xFF7A_5CFF,
        "gb" => 0xFF8D_B600,
        "gbc" => 0xFF2F_B3A0,
        "gba" => 0xFF4C_6EF5,
        "n64" => 0xFF2F_B344,
        "nds" => 0xFF9A_A4B2,
        "genesis" | "megadrive" => 0xFF1C_7ED6,
        "psx" | "ps" => 0xFF86_8E96,
        _ => color_for(slug),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_stable_and_opaque() {
        assert_eq!(color_for("Sky Garden"), color_for("Sky Garden"));
        assert_ne!(color_for("Sky Garden"), color_for("Harbor Lights"));
        assert_eq!(color_for("x") >> 24, 0xFF);
        assert_eq!(platform_color("snes"), 0xFF7A_5CFF);
        assert_eq!(platform_color("wonderswan") >> 24, 0xFF);
    }

    #[tokio::test]
    async fn requests_are_deduplicated_until_retry() {
        let client = rd_romm::RommClient::new(
            rd_romm::ServerUrl::parse("http://127.0.0.1:9").unwrap(),
            rd_romm::ClientConfig::default(),
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let art = Artwork::new(Arc::new(MediaCache::new(
            dir.path().to_owned(),
            Arc::new(client),
            1 << 20,
        )));
        art.request([("/a.png".to_owned(), 256), ("/a.png".to_owned(), 256)]);
        art.request([("/a.png".to_owned(), 256), ("".to_owned(), 256)]);
        assert_eq!(art.get(Some("/b.png"), 128), None);
        assert_eq!(art.get(None, 128), None);
        let mut rx = art.rx.lock().unwrap().take().unwrap();
        let mut got = Vec::new();
        while let Ok(r) = rx.try_recv() {
            got.push(r);
        }
        assert_eq!(
            got,
            vec![("/a.png".to_owned(), 256), ("/b.png".to_owned(), 128)]
        );
    }
}
