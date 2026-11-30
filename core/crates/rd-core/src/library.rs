//! The game library of the paired server: the mirror and its sync
//! (`rd_library::LibraryService`), the artwork cache (`rd_media`), and what
//! the launch pipeline and the save locator need to know about a game and
//! its install (`rd_library::{query, install}`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rd_db::rusqlite::{Connection, OptionalExtension, params};
use rd_emu::GameFiles;
use rd_library::{LibraryService, install, query};
use rd_media::MediaCache;
use rd_model::{GameId, InstallState, ServerId};
use rd_romm::RommClient;

use crate::Db;
use crate::error::{CoreError, Result};

/// The artwork cache's size cap: 1 GB on Android, 2 GB on desktop.
pub const MEDIA_CAP_BYTES: u64 = if cfg!(target_os = "android") {
    1 << 30
} else {
    2 << 30
};

/// A game of the mirrored catalog, as far as launching needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInfo {
    pub id: GameId,
    pub name: String,
    pub fs_name: String,
    pub platform_id: i64,
    /// The RomM platform slug (the catalog's platform id or an alias).
    pub platform_slug: String,
    pub platform_fs_slug: String,
    pub platform_name: String,
}

/// A game's install on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledGame {
    pub game: GameId,
    pub state: InstallState,
    /// The files a player opens; `None` while nothing is on disk yet.
    pub files: Option<GameFiles>,
    /// The RomM file the save lineage is keyed on for 5.5 channels: the
    /// first disc's file for multi-disc games (design 03 §3.4).
    pub primary_file_id: Option<i64>,
}

impl InstalledGame {
    /// Installed (or kept after the server dropped it), and the file to open
    /// is on disk.
    pub fn is_playable(&self) -> bool {
        matches!(self.state, InstallState::Installed | InstallState::Orphaned)
            && self.files.as_ref().is_some_and(|f| f.rom.is_file())
    }
}

/// Extensions of disc images: a game with several is multi-disc.
const DISC_EXTENSIONS: &[&str] = &[
    "cue", "chd", "iso", "cso", "pbp", "gdi", "ccd", "mds", "rvz", "gcz", "wbfs", "cdi",
];

fn extension(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The library of one paired server.
pub struct Library {
    db: Db,
    server_id: ServerId,
    service: LibraryService,
    media: Arc<MediaCache>,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("server_id", &self.server_id)
            .finish_non_exhaustive()
    }
}

impl Library {
    /// The library for a paired server. The `server` row (with the user)
    /// must exist before the service writes anything.
    pub fn new(db: Db, client: RommClient, server_id: ServerId, media_dir: PathBuf) -> Self {
        let client = Arc::new(client);
        let media = Arc::new(MediaCache::new(media_dir, client.clone(), MEDIA_CAP_BYTES));
        let service = LibraryService::new(db.clone(), client, server_id, media.clone());
        Self {
            db,
            server_id,
            service,
            media,
        }
    }

    pub fn service(&self) -> &LibraryService {
        &self.service
    }

    pub fn media(&self) -> &Arc<MediaCache> {
        &self.media
    }

    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self
            .db
            .lock()
            .map_err(|_| CoreError::Internal("database lock poisoned".into()))?;
        f(&conn)
    }

    /// A game of the mirror (removed or hidden ones included).
    pub fn game(&self, game: GameId) -> Result<Option<GameInfo>> {
        let server = self.server_id;
        self.with_db(|c| {
            let Some(row) = query::game(c, server, game).map_err(CoreError::from_anyhow)? else {
                return Ok(None);
            };
            let fs_slug: Option<String> = c
                .query_row(
                    "SELECT fs_slug FROM platform WHERE server_id = ?1 AND id = ?2",
                    params![server.0, row.platform_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(Some(GameInfo {
                id: GameId(row.id),
                name: row.name,
                fs_name: row.fs_name,
                platform_id: row.platform_id,
                platform_slug: row.platform_slug,
                platform_fs_slug: fs_slug.unwrap_or_default(),
                platform_name: row.platform_name,
            }))
        })
    }

    /// The game's install, with the files a player opens: the playlist or
    /// first descriptor `install::launch_path` picks, the discs, and the
    /// `.m3u` when there is one.
    pub fn install(&self, game: GameId) -> Result<Option<InstalledGame>> {
        let server = self.server_id;
        self.with_db(|c| {
            let Some(row) = install::get(c, server, game).map_err(CoreError::from_anyhow)? else {
                return Ok(None);
            };
            let launch = install::launch_path(c, server, game).map_err(CoreError::from_anyhow)?;
            let mut content =
                install::content_paths(c, server, game).map_err(CoreError::from_anyhow)?;
            // Disc order: "Disc 2" before "Disc 10", whatever order they were stored in.
            content.sort_by(|a, b| {
                rd_library::natural_cmp(&a.to_string_lossy(), &b.to_string_lossy())
            });
            let base = install::base_dir(c, &row).unwrap_or_default();
            let first_descriptor = || {
                content
                    .iter()
                    .find(|p| DISC_EXTENSIONS.contains(&extension(p).as_str()))
                    .or_else(|| content.iter().find(|p| extension(p) != "m3u"))
                    .cloned()
            };
            let (m3u, rom) = match launch {
                Some(p) if extension(&p) == "m3u" => {
                    let rom = first_descriptor().unwrap_or_else(|| p.clone());
                    (Some(p), Some(rom))
                }
                other => (None, other),
            };
            let files = rom.map(|rom| {
                let discs: Vec<PathBuf> = content
                    .iter()
                    .filter(|p| DISC_EXTENSIONS.contains(&extension(p).as_str()))
                    .cloned()
                    .collect();
                GameFiles {
                    rom,
                    discs: if discs.len() > 1 { discs } else { Vec::new() },
                    m3u,
                }
            });
            let file_id = |path: &Path| {
                row.files
                    .iter()
                    .find(|f| install::file_path(&base, f) == path)
                    .map(|f| f.file_id)
                    .filter(|id| *id != install::GENERATED_FILE_ID)
            };
            let primary_file_id = files.as_ref().and_then(|f| file_id(&f.rom)).or_else(|| {
                row.files
                    .iter()
                    .map(|f| f.file_id)
                    .find(|id| *id != install::GENERATED_FILE_ID)
            });
            Ok(Some(InstalledGame {
                game,
                state: row.state,
                files,
                primary_file_id,
            }))
        })
    }

    /// Games installed on this device (background save sync covers these).
    pub fn installed_games(&self) -> Result<Vec<GameId>> {
        self.with_db(|c| {
            let mut stmt = c.prepare(
                "SELECT game_id FROM install WHERE server_id = ?1 AND state = 'installed' ORDER BY game_id",
            )?;
            let ids = stmt
                .query_map([self.server_id.0], |r| r.get::<_, i64>(0))?
                .collect::<rd_db::rusqlite::Result<Vec<_>>>()?;
            Ok(ids.into_iter().map(GameId).collect())
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use rd_romm::{ClientConfig, ServerUrl};

    use super::*;

    /// A library whose server cannot be reached (for local reads).
    pub(crate) fn offline_library(db: Db, dir: &Path) -> Library {
        let client = RommClient::new(
            ServerUrl::parse("http://127.0.0.1:9").unwrap(),
            ClientConfig::default(),
        )
        .unwrap();
        Library::new(db, client, ServerId(1), dir.join("media"))
    }

    fn seed(conn: &Connection, root: &Path) {
        conn.execute_batch(&format!(
            "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 'x', '[]', 'u');
             INSERT INTO platform (server_id, id, slug, fs_slug, name) VALUES (1, 3, 'psx', 'psx', 'PlayStation');
             INSERT INTO platform (server_id, id, slug, fs_slug, name, display_name) VALUES (1, 4, 'snes', 'sfc', 'SNES', 'Super Nintendo');
             INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
                 VALUES (1, 10, 3, 'Twin Discs', 'twin discs', 'Twin Discs (USA)', 'Twin Discs (USA)');
             INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
                 VALUES (1, 11, 4, 'Sky Garden', 'sky garden', 'Sky Garden (USA).sfc', 'Sky Garden (USA)');
             INSERT INTO library_root (id, path, created_at) VALUES (1, '{}', 'now');
             INSERT INTO install (server_id, game_id, root_id, rel_path, state, files) VALUES
                 (1, 10, 1, 'psx/Twin Discs (USA)', 'installed',
                  '[{{\"file_id\": 102, \"rel_path\": \"psx/Twin Discs (USA)/Twin Discs (USA) (Disc 2).cue\", \"size\": 1, \"verified\": true}},
                    {{\"file_id\": 101, \"rel_path\": \"psx/Twin Discs (USA)/Twin Discs (USA) (Disc 1).cue\", \"size\": 1, \"verified\": true}},
                    {{\"file_id\": 103, \"rel_path\": \"psx/Twin Discs (USA)/Twin Discs (USA) (Disc 1).bin\", \"size\": 1, \"verified\": true}},
                    {{\"file_id\": 0, \"rel_path\": \"psx/Twin Discs (USA)/Twin Discs (USA).m3u\", \"size\": 1, \"verified\": true}}]');
             INSERT INTO install (server_id, game_id, root_id, rel_path, state, files) VALUES
                 (1, 11, 1, 'snes/Sky Garden (USA).sfc', 'installed',
                  '[{{\"file_id\": 110, \"rel_path\": \"snes/Sky Garden (USA).sfc\", \"size\": 3, \"verified\": true}}]');",
            root.display()
        ))
        .unwrap();
    }

    #[test]
    fn reads_games_and_installs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("lib");
        std::fs::create_dir_all(root.join("psx/Twin Discs (USA)")).unwrap();
        std::fs::create_dir_all(root.join("snes")).unwrap();
        std::fs::write(root.join("snes/Sky Garden (USA).sfc"), b"rom").unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        seed(&conn, &root);
        let lib = offline_library(Arc::new(Mutex::new(conn)), dir.path());

        let g = lib.game(GameId(11)).unwrap().unwrap();
        assert_eq!(
            (
                g.platform_slug.as_str(),
                g.platform_fs_slug.as_str(),
                g.platform_name.as_str()
            ),
            ("snes", "sfc", "Super Nintendo")
        );
        assert_eq!(lib.game(GameId(99)).unwrap(), None);

        let single = lib.install(GameId(11)).unwrap().unwrap();
        assert_eq!(
            single.files.as_ref().unwrap().rom,
            root.join("snes/Sky Garden (USA).sfc")
        );
        assert_eq!(single.primary_file_id, Some(110));
        assert!(single.is_playable());

        let multi = lib.install(GameId(10)).unwrap().unwrap();
        let folder = root.join("psx/Twin Discs (USA)");
        let files = multi.files.as_ref().unwrap();
        assert_eq!(files.rom, folder.join("Twin Discs (USA) (Disc 1).cue"));
        assert_eq!(
            files.discs,
            vec![
                folder.join("Twin Discs (USA) (Disc 1).cue"),
                folder.join("Twin Discs (USA) (Disc 2).cue")
            ]
        );
        assert_eq!(files.m3u, Some(folder.join("Twin Discs (USA).m3u")));
        assert_eq!(multi.primary_file_id, Some(101));
        // The disc file is not on disk.
        assert!(!multi.is_playable());

        assert_eq!(lib.installed_games().unwrap(), vec![GameId(10), GameId(11)]);
        assert_eq!(lib.install(GameId(12)).unwrap(), None);
    }
}
