//! The core's view of the game library: what the launch pipeline and the save
//! locator need to know about a game and its install.
//!
//! WIRE-LIBRARY: `rd-library`, `rd-download` and `rd-media` are being built in
//! parallel. Until they are merged, [`DbLibrary`] reads the shipped schema-v1
//! tables (`game`, `platform`, `install`, `library_root`) directly, and the
//! library operations (sync, refresh, intents) return
//! [`CoreError::LibraryNotWired`]. Wiring means replacing the bodies of
//! [`connect`] and [`DbLibrary`] with calls into
//! `rd_library::{LibraryService, query, install}`; nothing else in the core
//! depends on how the port is implemented.

use std::cmp::Ordering;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use rd_db::rusqlite::{Connection, OptionalExtension, params};
use rd_emu::GameFiles;
use rd_model::{GameId, InstallState, ServerId};
use serde::Deserialize;

use crate::Db;
use crate::error::{CoreError, Result};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A game of the mirrored catalog, as far as launching needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInfo {
    pub id: GameId,
    pub name: String,
    pub fs_name: String,
    pub fs_name_no_ext: String,
    pub platform_id: i64,
    /// The RomM platform slug (the catalog's platform id or an alias).
    pub platform_slug: String,
    pub platform_fs_slug: String,
    pub platform_name: String,
}

/// A game installed on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledGame {
    pub game: GameId,
    pub state: InstallState,
    /// The files a player opens.
    pub files: GameFiles,
    /// The RomM file the save lineage is keyed on for 5.5 channels: the
    /// first disc's file for multi-disc games (design 03 §3.4).
    pub primary_file_id: Option<i64>,
}

impl InstalledGame {
    /// Installed, and the file to open is on disk.
    pub fn is_playable(&self) -> bool {
        self.state == InstallState::Installed && self.files.rom.is_file()
    }
}

/// What the core needs from the library. One instance per paired server.
pub trait LibraryPort: Send + Sync {
    fn game(&self, game: GameId) -> Result<Option<GameInfo>>;
    fn install(&self, game: GameId) -> Result<Option<InstalledGame>>;
    /// Games installed on this device (background save sync covers these).
    fn installed_games(&self) -> Result<Vec<GameId>>;
    /// The first sync after pairing has not completed yet.
    fn needs_full_sync(&self) -> Result<bool>;
    /// The first sync after pairing (design 02 §2.4).
    fn full_sync(&self) -> BoxFuture<'_, Result<()>>;
    /// A delta refresh (design 02 §2.4).
    fn refresh(&self) -> BoxFuture<'_, Result<()>>;
    /// Send queued favourite/collection/property intents (design 02 §2.9).
    fn flush_intents(&self) -> BoxFuture<'_, Result<()>>;
}

/// The library for a paired server.
///
/// WIRE-LIBRARY: build `rd_library::LibraryService::new(db, client, server_id,
/// media)` here (with `rd_media::MediaCache::new(paths.media_dir(), client, cap)`)
/// and return a port over it.
pub fn connect(db: Db, _client: rd_romm::RommClient, server_id: ServerId) -> Box<dyn LibraryPort> {
    Box::new(DbLibrary::new(db, server_id))
}

/// Reads the mirror and install tables directly (see the module docs).
pub struct DbLibrary {
    db: Db,
    server_id: ServerId,
}

/// One entry of `install.files`.
#[derive(Debug, Clone, Deserialize)]
struct InstallFile {
    file_id: i64,
    rel_path: String,
}

/// Extensions of disc images: a game with several is multi-disc.
const DISC_EXTENSIONS: &[&str] = &[
    "cue", "chd", "iso", "cso", "pbp", "gdi", "ccd", "mds", "rvz", "gcz", "wbfs", "cdi",
];

fn extension(p: &str) -> String {
    Path::new(p)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Natural order: "Disc 2" before "Disc 10".
pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = a.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    a.next();
                }
                let mut nb = String::new();
                while let Some(c) = b.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    b.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.to_lowercase().cmp(y.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// The files to open for an install rooted at `base` (a file or a folder).
fn content_of(base: &Path, files: &[InstallFile]) -> (GameFiles, Option<i64>) {
    let mut files: Vec<&InstallFile> = files.iter().collect();
    files.sort_by(|a, b| natural_cmp(&a.rel_path, &b.rel_path));
    if !base.is_dir() {
        return (GameFiles::single(base), files.first().map(|f| f.file_id));
    }
    let path = |f: &InstallFile| base.join(&f.rel_path);
    let discs: Vec<&&InstallFile> = files
        .iter()
        .filter(|f| DISC_EXTENSIONS.contains(&extension(&f.rel_path).as_str()))
        .collect();
    let m3u = files
        .iter()
        .find(|f| extension(&f.rel_path) == "m3u")
        .map(|f| path(f))
        .or_else(|| {
            let name = base.file_name()?.to_string_lossy().into_owned();
            Some(base.join(format!("{name}.m3u"))).filter(|p| p.is_file())
        });
    let first = discs.first().map(|f| **f).or_else(|| {
        files
            .iter()
            .copied()
            .find(|f| extension(&f.rel_path) != "m3u")
    });
    let rom = first.map(path).unwrap_or_else(|| base.to_owned());
    let game = GameFiles {
        rom,
        discs: if discs.len() > 1 {
            discs.iter().map(|f| path(f)).collect()
        } else {
            Vec::new()
        },
        m3u,
    };
    (game, first.map(|f| f.file_id))
}

impl DbLibrary {
    pub fn new(db: Db, server_id: ServerId) -> Self {
        Self { db, server_id }
    }

    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self
            .db
            .lock()
            .map_err(|_| CoreError::Internal("database lock poisoned".into()))?;
        f(&conn)
    }
}

impl LibraryPort for DbLibrary {
    fn game(&self, game: GameId) -> Result<Option<GameInfo>> {
        // WIRE-LIBRARY: rd_library::query::game (with its platform).
        self.with_db(|c| {
            Ok(c.query_row(
                "SELECT g.id, g.name, g.fs_name, g.fs_name_no_ext, g.platform_id,
                        COALESCE(p.slug, ''), COALESCE(p.fs_slug, ''),
                        COALESCE(p.display_name, p.name, '')
                 FROM game g LEFT JOIN platform p ON p.server_id = g.server_id AND p.id = g.platform_id
                 WHERE g.server_id = ?1 AND g.id = ?2",
                params![self.server_id.0, game.0],
                |r| {
                    Ok(GameInfo {
                        id: GameId(r.get(0)?),
                        name: r.get(1)?,
                        fs_name: r.get(2)?,
                        fs_name_no_ext: r.get(3)?,
                        platform_id: r.get(4)?,
                        platform_slug: r.get(5)?,
                        platform_fs_slug: r.get(6)?,
                        platform_name: r.get(7)?,
                    })
                },
            )
            .optional()?)
        })
    }

    fn install(&self, game: GameId) -> Result<Option<InstalledGame>> {
        // WIRE-LIBRARY: rd_library::install::{get, content_paths}.
        let row = self.with_db(|c| {
            Ok(c.query_row(
                "SELECT i.state, i.rel_path, i.linked_path, i.files, r.path
                 FROM install i LEFT JOIN library_root r ON r.id = i.root_id
                 WHERE i.server_id = ?1 AND i.game_id = ?2",
                params![self.server_id.0, game.0],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .optional()?)
        })?;
        let Some((state, rel, linked, files, root)) = row else {
            return Ok(None);
        };
        let state = InstallState::parse(&state).unwrap_or(InstallState::NotInstalled);
        let base = match (linked, root, rel) {
            (Some(linked), _, _) => PathBuf::from(linked),
            (None, Some(root), Some(rel)) => Path::new(&root).join(rel),
            (None, Some(root), None) => PathBuf::from(root),
            (None, None, _) => return Ok(None),
        };
        let files: Vec<InstallFile> = serde_json::from_str(&files).unwrap_or_default();
        let (files, primary_file_id) = content_of(&base, &files);
        Ok(Some(InstalledGame {
            game,
            state,
            files,
            primary_file_id,
        }))
    }

    fn installed_games(&self) -> Result<Vec<GameId>> {
        // WIRE-LIBRARY: rd_library's list of installed games.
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

    fn needs_full_sync(&self) -> Result<bool> {
        // WIRE-LIBRARY: rd_library::LibraryService::needs_full_sync.
        Ok(false)
    }

    fn full_sync(&self) -> BoxFuture<'_, Result<()>> {
        // WIRE-LIBRARY: rd_library::LibraryService::full_sync(progress).
        Box::pin(async { Err(CoreError::LibraryNotWired) })
    }

    fn refresh(&self) -> BoxFuture<'_, Result<()>> {
        // WIRE-LIBRARY: rd_library::LibraryService::refresh(progress).
        Box::pin(async { Err(CoreError::LibraryNotWired) })
    }

    fn flush_intents(&self) -> BoxFuture<'_, Result<()>> {
        // WIRE-LIBRARY: rd_library::LibraryService::flush_intents.
        Box::pin(async { Err(CoreError::LibraryNotWired) })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn natural_order_sorts_numbers_by_value() {
        let mut v = vec!["Disc 10.cue", "Disc 2.cue", "disc 1.cue", "Disc 02b.cue"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            v,
            ["disc 1.cue", "Disc 2.cue", "Disc 02b.cue", "Disc 10.cue"]
        );
    }

    fn seed(conn: &Connection, root: &Path) {
        conn.execute_batch(&format!(
            "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 'x', '[]', 'u');
             INSERT INTO platform (server_id, id, slug, fs_slug, name) VALUES (1, 3, 'psx', 'psx', 'PlayStation');
             INSERT INTO platform (server_id, id, slug, fs_slug, name, display_name) VALUES (1, 4, 'snes', 'snes', 'SNES', 'Super Nintendo');
             INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
                 VALUES (1, 10, 3, 'Twin Discs', 'twin discs', 'Twin Discs (USA)', 'Twin Discs (USA)');
             INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
                 VALUES (1, 11, 4, 'Sky Garden', 'sky garden', 'Sky Garden (USA).sfc', 'Sky Garden (USA)');
             INSERT INTO library_root (id, path, created_at) VALUES (1, '{}', 'now');
             INSERT INTO install (server_id, game_id, root_id, rel_path, state, files) VALUES
                 (1, 10, 1, 'psx/Twin Discs (USA)', 'installed',
                  '[{{\"file_id\": 102, \"rel_path\": \"Twin Discs (USA) (Disc 2).cue\"}},
                    {{\"file_id\": 101, \"rel_path\": \"Twin Discs (USA) (Disc 1).cue\"}},
                    {{\"file_id\": 103, \"rel_path\": \"Twin Discs (USA) (Disc 1).bin\"}}]');
             INSERT INTO install (server_id, game_id, root_id, rel_path, state, files) VALUES
                 (1, 11, 1, 'snes/Sky Garden (USA).sfc', 'installed',
                  '[{{\"file_id\": 110, \"rel_path\": \"Sky Garden (USA).sfc\", \"size\": 4}}]');",
            root.display()
        ))
        .unwrap();
    }

    #[test]
    fn reads_games_and_installs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("psx/Twin Discs (USA)")).unwrap();
        std::fs::create_dir_all(root.join("snes")).unwrap();
        std::fs::write(root.join("snes/Sky Garden (USA).sfc"), b"rom").unwrap();
        std::fs::write(root.join("psx/Twin Discs (USA)/Twin Discs (USA).m3u"), b"x").unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        seed(&conn, root);
        let lib = DbLibrary::new(Arc::new(Mutex::new(conn)), ServerId(1));

        let g = lib.game(GameId(11)).unwrap().unwrap();
        assert_eq!(
            (g.platform_slug.as_str(), g.platform_name.as_str()),
            ("snes", "Super Nintendo")
        );
        assert_eq!(lib.game(GameId(99)).unwrap(), None);

        let single = lib.install(GameId(11)).unwrap().unwrap();
        assert_eq!(single.files.rom, root.join("snes/Sky Garden (USA).sfc"));
        assert_eq!(single.primary_file_id, Some(110));
        assert!(single.is_playable());

        let multi = lib.install(GameId(10)).unwrap().unwrap();
        let dir = root.join("psx/Twin Discs (USA)");
        assert_eq!(multi.files.rom, dir.join("Twin Discs (USA) (Disc 1).cue"));
        assert_eq!(
            multi.files.discs,
            vec![
                dir.join("Twin Discs (USA) (Disc 1).cue"),
                dir.join("Twin Discs (USA) (Disc 2).cue")
            ]
        );
        assert_eq!(multi.files.m3u, Some(dir.join("Twin Discs (USA).m3u")));
        assert_eq!(multi.primary_file_id, Some(101));
        // The disc file is not on disk.
        assert!(!multi.is_playable());

        assert_eq!(lib.installed_games().unwrap(), vec![GameId(10), GameId(11)]);
        assert_eq!(lib.install(GameId(12)).unwrap(), None);
    }
}
