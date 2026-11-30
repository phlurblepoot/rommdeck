//! Integration tests against the local RomM testbed (`./testbed/bootstrap.sh`).
//!
//! ```text
//! RD_TESTBED_54=http://localhost:8541 RD_TESTBED_55=http://localhost:8550 \
//!     cargo test -p rd-media --test testbed -- --ignored
//! ```
//!
//! The synthetic library is unidentified, so it usually has no covers. When
//! the server has none, the cover path is served by a local HTTP fixture
//! instead; the server is still used to check that a bare (non-resource)
//! path, which RomM answers with its web app's HTML, is refused.

use std::io::Cursor;
use std::sync::Arc;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use rd_media::MediaCache;
use rd_romm::{ClientConfig, DEFAULT_SCOPES, RomFilter, RommClient, ServerUrl};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn testbed(var: &str) -> Option<ServerUrl> {
    match std::env::var(var) {
        Ok(url) if !url.trim().is_empty() => Some(ServerUrl::parse(&url).expect("testbed URL")),
        _ => {
            eprintln!("{var} is not set; skipping");
            None
        }
    }
}

async fn admin(server: &ServerUrl) -> RommClient {
    let client = RommClient::new(server.clone(), ClientConfig::default()).unwrap();
    let tokens = client
        .password_grant("admin", "rommdeck-test", DEFAULT_SCOPES)
        .await
        .expect("password grant");
    client.set_token(Some(tokens.access_token));
    client
}

async fn thumbnails_a_cover(server: ServerUrl) {
    let client = admin(&server).await;
    let roms = client
        .fetch_roms(RomFilter::default())
        .collect_all()
        .await
        .unwrap();
    assert!(!roms.is_empty());
    let dir = tempfile::tempdir().unwrap();
    let cover = roms
        .iter()
        .find_map(|r| r.path_cover_small.clone().or(r.path_cover_large.clone()));

    // Keep the fixture alive for the whole test when it is used.
    let mut _fixture = None;
    let (cache, cover) = match cover {
        Some(cover) => {
            eprintln!("thumbnailing a cover from the server");
            (
                MediaCache::new(dir.path().join("media"), Arc::new(client.clone()), 64 << 20),
                cover,
            )
        }
        None => {
            eprintln!("the server has no covers; using a local fixture");
            let fixture = MockServer::start().await;
            let mut png = Vec::new();
            DynamicImage::ImageRgb8(RgbImage::from_pixel(264, 352, Rgb([30, 90, 200])))
                .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
                .unwrap();
            Mock::given(method("GET"))
                .and(path("/assets/romm/resources/roms/1/1/cover/small.png"))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_bytes(png)
                        .insert_header("content-type", "image/png"),
                )
                .mount(&fixture)
                .await;
            let local = RommClient::new(
                ServerUrl::parse(&fixture.uri()).unwrap(),
                ClientConfig::default(),
            )
            .unwrap();
            _fixture = Some(fixture);
            (
                MediaCache::new(dir.path().join("media"), Arc::new(local), 64 << 20),
                "/assets/romm/resources/roms/1/1/cover/small.png?ts=2026-11-30 17:43:47".to_owned(),
            )
        }
    };
    let thumb = cache.thumbnail(&cover, 128).await.unwrap();
    let img = image::open(&thumb).unwrap();
    assert!(img.width() <= 128);
    assert_eq!(cache.cached(&cover, 128), Some(thumb));
    assert!(cache.color(&cover).is_some_and(|c| c >> 24 == 0xFF));

    // RomM answers a path outside /assets/romm/resources with its web app
    // (HTML, status 200): never cached as an image.
    let server_cache = MediaCache::new(dir.path().join("server"), Arc::new(client), 64 << 20);
    assert!(server_cache.thumbnail("/roms/cover.png", 64).await.is_err());
    assert!(
        server_cache
            .thumbnail("/assets/romm/resources/roms/0/0/cover/missing.png", 64)
            .await
            .is_err()
    );
    assert_eq!(server_cache.usage_bytes().unwrap(), 0);
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn thumbnails_a_cover_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        thumbnails_a_cover(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn thumbnails_a_cover_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        thumbnails_a_cover(s).await;
    }
}
