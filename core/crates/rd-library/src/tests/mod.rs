//! Unit tests: in-memory databases, fixture-shaped JSON and a fake server.

mod fake;
mod install_tests;
mod mirror_tests;
mod query_tests;
mod search_tests;
mod sync_tests;

use std::sync::{Arc, Mutex};

use rd_media::MediaCache;
use rd_model::ServerId;
use rd_romm::{Rom, RommClient};
use serde_json::Value;

use crate::{Db, LibraryService};

pub const SERVER: ServerId = ServerId(1);

/// An in-memory database with the full schema and one server row.
pub fn db() -> Db {
    let conn = rd_db::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO server (id, name, base_urls, client_device_identifier, username, user_id)
         VALUES (1, 'test', '[]', 'device', 'admin', 1)",
        [],
    )
    .unwrap();
    Arc::new(Mutex::new(conn))
}

pub fn service(db: &Db, client: RommClient) -> LibraryService {
    let client = Arc::new(client);
    let media = Arc::new(MediaCache::new(
        std::env::temp_dir().join("rd-library-unit-media-unused"),
        client.clone(),
        1 << 20,
    ));
    LibraryService::new(db.clone(), client, SERVER, media)
}

pub fn rom(v: Value) -> Rom {
    serde_json::from_value(v).unwrap()
}
