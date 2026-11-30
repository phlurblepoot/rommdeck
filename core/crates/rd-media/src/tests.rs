//! Media cache tests against a local HTTP fixture (wiremock).

use std::io::Cursor;
use std::time::{Duration, SystemTime};

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use rd_romm::{ClientConfig, ServerUrl};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

fn png(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb(color)))
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

async fn setup(cap: u64) -> (MockServer, tempfile::TempDir, MediaCache) {
    let server = MockServer::start().await;
    let client = RommClient::new(
        ServerUrl::parse(&server.uri()).unwrap(),
        ClientConfig::default(),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = MediaCache::new(dir.path().join("media"), Arc::new(client), cap);
    (server, dir, cache)
}

const COVER: &str = "/assets/romm/resources/roms/1/7/cover/small.png?ts=2026-11-30 17:43:41";

#[tokio::test]
async fn fetches_resizes_caches_and_remembers_the_colour() {
    let (server, _dir, cache) = setup(64 << 20).await;
    Mock::given(method("GET"))
        .and(path("/assets/romm/resources/roms/1/7/cover/small.png"))
        .and(query_param("ts", "2026-11-30 17:43:41"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(png(400, 600, [200, 20, 20]))
                .insert_header("content-type", "image/png"),
        )
        .expect(1)
        .mount(&server)
        .await;

    assert_eq!(cache.cached(COVER, 128), None);
    assert_eq!(cache.color(COVER), None);
    let path = cache.thumbnail(COVER, 128).await.unwrap();
    assert!(path.starts_with(cache.dir()));
    assert_eq!(path.extension().unwrap(), "webp");
    let img = image::open(&path).unwrap();
    assert_eq!((img.width(), img.height()), (128, 192));
    assert_eq!(cache.cached(COVER, 128), Some(path.clone()));
    assert_eq!(cache.color(COVER), Some(0xFFC8_1414));

    // A second call is served from the cache (the mock expects one request).
    assert_eq!(cache.thumbnail(COVER, 128).await.unwrap(), path);
    // Another width is another entry.
    assert_eq!(cache.cached(COVER, 256), None);

    // The colour survives a restart.
    let client = Arc::new(
        RommClient::new(
            ServerUrl::parse(&server.uri()).unwrap(),
            ClientConfig::default(),
        )
        .unwrap(),
    );
    let again = MediaCache::new(cache.dir().to_path_buf(), client, 64 << 20);
    assert_eq!(again.color(COVER), Some(0xFFC8_1414));
    assert_eq!(again.cached(COVER, 128), Some(path));
}

#[tokio::test]
async fn a_new_ts_is_a_new_entry() {
    let (server, _dir, cache) = setup(64 << 20).await;
    Mock::given(method("GET"))
        .and(path("/assets/romm/resources/roms/1/7/cover/small.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png(64, 64, [0, 0, 255])))
        .expect(2)
        .mount(&server)
        .await;
    let a = cache
        .thumbnail("/assets/romm/resources/roms/1/7/cover/small.png?ts=1", 32)
        .await
        .unwrap();
    let b = cache
        .thumbnail("/assets/romm/resources/roms/1/7/cover/small.png?ts=2", 32)
        .await
        .unwrap();
    assert_ne!(a, b);
}

#[tokio::test]
async fn html_pages_and_errors_are_not_cached() {
    let (server, _dir, cache) = setup(64 << 20).await;
    Mock::given(method("GET"))
        .and(path("/roms/1/cover.png"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string("<!doctype html><html></html>")
                .insert_header("content-type", "text/html; charset=utf-8"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/assets/romm/resources/missing.png"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    assert!(cache.thumbnail("/roms/1/cover.png", 64).await.is_err());
    assert!(
        cache
            .thumbnail("/assets/romm/resources/missing.png", 64)
            .await
            .is_err()
    );
    assert!(cache.thumbnail("", 64).await.is_err());
    assert_eq!(cache.usage_bytes().unwrap(), 0);
}

#[tokio::test]
async fn resolves_provider_paths_and_absolute_urls() {
    let (server, _dir, cache) = setup(64 << 20).await;
    let base = server.uri();
    assert_eq!(
        cache
            .url_for("roms/6/10/ss/fanart #1.png")
            .unwrap()
            .as_str(),
        format!("{base}/assets/romm/resources/roms/6/10/ss/fanart%20%231.png")
    );
    assert_eq!(
        cache
            .url_for("https://images.example.com/t_cover_big/abc.jpg")
            .unwrap()
            .as_str(),
        "https://images.example.com/t_cover_big/abc.jpg"
    );
    // An absolute URL on the RomM server itself is fetched too.
    Mock::given(method("GET"))
        .and(path("/cover.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png(8, 8, [0, 255, 0])))
        .mount(&server)
        .await;
    let p = cache
        .thumbnail(&format!("{base}/cover.png"), 4)
        .await
        .unwrap();
    assert!(p.is_file());
}

#[tokio::test]
async fn prefetch_fetches_every_path_best_effort() {
    let (server, _dir, cache) = setup(64 << 20).await;
    Mock::given(method("GET"))
        .and(path("/assets/romm/resources/ok.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png(20, 20, [1, 2, 3])))
        .mount(&server)
        .await;
    let paths: Vec<String> = (0..20)
        .map(|i| format!("/assets/romm/resources/ok.png?ts={i}"))
        .chain(["/assets/romm/resources/broken.png".to_owned()])
        .collect();
    cache.prefetch(paths.clone(), 16).await;
    for p in &paths[..20] {
        assert!(cache.cached(p, 16).is_some(), "{p}");
    }
    assert!(cache.cached(&paths[20], 16).is_none());
}

fn put(cache: &MediaCache, name: &str, size: usize, age_secs: u64) -> PathBuf {
    let key = thumb_key(name, 1);
    let path = cache.thumb_path(&key, ThumbFormat::WebP);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, vec![0u8; size]).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
    path
}

#[tokio::test]
async fn evicts_least_recently_used_first() {
    let (_server, _dir, cache) = setup(2500).await;
    assert_eq!(cache.evict_to_cap().unwrap(), 0, "empty cache");
    let oldest = put(&cache, "a", 1000, 50_000);
    let old = put(&cache, "b", 1000, 40_000);
    let newer = put(&cache, "c", 1000, 30_000);
    let newest = put(&cache, "d", 1000, 10);
    assert_eq!(cache.usage_bytes().unwrap(), 4000);

    // Reading "a" makes it the most recently used.
    assert_eq!(cache.cached("a", 1), Some(oldest.clone()));

    assert_eq!(cache.evict_to_cap().unwrap(), 2000);
    assert!(oldest.exists(), "touched on read");
    assert!(!old.exists() && !newer.exists());
    assert!(newest.exists());
    assert_eq!(cache.usage_bytes().unwrap(), 2000);
    assert_eq!(cache.evict_to_cap().unwrap(), 0, "already under the cap");

    // Stale temporary files are cleaned up and never counted.
    let tmp = oldest.with_extension("webp.tmp1-1");
    std::fs::write(&tmp, [0u8; 10]).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&tmp)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(7200))
        .unwrap();
    assert_eq!(cache.usage_bytes().unwrap(), 2000);
    assert!(!tmp.exists());
}

/// An image of noise, which compresses badly (so its thumbnail is large).
fn noise_png(side: u32) -> Vec<u8> {
    let mut state = 0x2545_F491_u32;
    let img = RgbImage::from_fn(side, side, |_, _| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let [r, g, b, _] = state.to_le_bytes();
        Rgb([r, g, b])
    });
    let mut out = Vec::new();
    DynamicImage::ImageRgb8(img)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

#[tokio::test]
async fn writing_past_the_cap_evicts_by_itself() {
    let (server, _dir, cache) = setup(300 << 10).await;
    Mock::given(method("GET"))
        .and(path("/assets/romm/resources/big.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(noise_png(256)))
        .mount(&server)
        .await;
    let old = put(&cache, "old", 200 << 10, 100);
    let new = cache
        .thumbnail("/assets/romm/resources/big.png", 256)
        .await
        .unwrap();
    let size = std::fs::metadata(&new).unwrap().len();
    assert!(size > 100 << 10 && size < 300 << 10, "{size}");
    assert!(!old.exists(), "eviction ran after 64 KiB were written");
    assert!(new.exists(), "the newest file stays");
}
