//! Install records (`install`, design 02 §2.5). The download queue
//! (`rd-download`) writes them; launching and the UI read them here.
//!
//! Paths: an install in a library root stores every path relative to that
//! root (`gb/Pocket Farm (USA).gb`, `psx/Twin Discs (USA)/…`). A *linked*
//! install (a file found in place, `root_id` NULL) stores absolute paths.

use std::path::{Path, PathBuf};

use rd_model::{GameId, InstallState, ServerId};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// An install of a game on this device.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InstallRow {
    pub game_id: i64,
    pub root_id: Option<i64>,
    /// The game's file or folder, relative to the root.
    pub rel_path: Option<String>,
    /// Absolute path of a linked install found in place.
    pub linked_path: Option<String>,
    pub state: InstallState,
    /// The files on disk once installed (empty while downloading).
    pub files: Vec<InstalledFile>,
    pub size_bytes: u64,
    pub installed_at: Option<String>,
    /// Why the last download failed.
    pub error: Option<String>,
}

/// One installed file. `file_id` is the RomM file it came from: files
/// extracted from an archive carry the archive's id, and a playlist RommDeck
/// wrote itself (`.m3u`) has id 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFile {
    pub file_id: i64,
    /// Relative to the library root (absolute for linked installs).
    pub rel_path: String,
    pub size: u64,
    pub sha1: Option<String>,
    /// The download was checked against the server's hash.
    pub verified: bool,
}

/// `file_id` of a file RommDeck generated (an `.m3u` playlist).
pub const GENERATED_FILE_ID: i64 = 0;

/// Descriptor files a player opens instead of the data files they list.
const DESCRIPTOR_EXTENSIONS: &[&str] = &["m3u", "cue", "gdi", "ccd", "mds"];

/// The install of a game, if any.
pub fn get(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Option<InstallRow>> {
    let row = conn
        .query_row(
            "SELECT game_id, root_id, rel_path, linked_path, state, files, size_bytes, installed_at, error
             FROM install WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, game.0],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, Option<String>>(8)?,
                ))
            },
        )
        .optional()?;
    let Some((game_id, root_id, rel_path, linked_path, state, files, size, installed_at, error)) =
        row
    else {
        return Ok(None);
    };
    Ok(Some(InstallRow {
        game_id,
        root_id,
        rel_path,
        linked_path,
        state: InstallState::parse(&state).unwrap_or(InstallState::Failed),
        files: serde_json::from_str(&files).unwrap_or_default(),
        size_bytes: size.max(0) as u64,
        installed_at,
        error,
    }))
}

/// The folder an install's relative paths start from: its root's path, or
/// nothing for linked installs (whose paths are absolute).
pub fn base_dir(conn: &Connection, row: &InstallRow) -> anyhow::Result<PathBuf> {
    match row.root_id {
        Some(root) => {
            let path: Option<String> = conn
                .query_row(
                    "SELECT path FROM library_root WHERE id = ?1",
                    params![root],
                    |r| r.get(0),
                )
                .optional()?;
            path.map(PathBuf::from)
                .ok_or_else(|| anyhow::anyhow!("library folder {root} is gone"))
        }
        None => Ok(PathBuf::new()),
    }
}

/// Absolute path of an installed file.
pub fn file_path(base: &Path, file: &InstalledFile) -> PathBuf {
    base.join(&file.rel_path)
}

/// Absolute paths of the installed game content files (in game_file order),
/// for launching. DLC, updates, manuals and RommDeck's own playlists are
/// left out; see [`launch_path`] for the one file to hand a player.
pub fn content_paths(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Vec<PathBuf>> {
    let Some(row) = get(conn, server, game)? else {
        return Ok(Vec::new());
    };
    let base = base_dir(conn, &row)?;
    let mut out = Vec::new();
    for f in row.files.iter().filter(|f| f.file_id != GENERATED_FILE_ID) {
        let category: Option<Option<String>> = conn
            .query_row(
                "SELECT category FROM game_file WHERE server_id = ?1 AND id = ?2",
                params![server.0, f.file_id],
                |r| r.get(0),
            )
            .optional()?;
        // A file the mirror no longer knows is kept: it was downloaded as content.
        if category.is_none_or(|c| crate::query::is_game_category(c.as_deref())) {
            out.push(file_path(&base, f));
        }
    }
    Ok(out)
}

/// The file to hand a player: RommDeck's `.m3u` when it wrote one, else the
/// first descriptor (`.cue`, `.gdi`, …), else the first content file.
pub fn launch_path(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Option<PathBuf>> {
    let Some(row) = get(conn, server, game)? else {
        return Ok(None);
    };
    let base = base_dir(conn, &row)?;
    if let Some(m3u) = row
        .files
        .iter()
        .find(|f| f.file_id == GENERATED_FILE_ID && has_extension(&f.rel_path, &["m3u"]))
    {
        return Ok(Some(file_path(&base, m3u)));
    }
    let content = content_paths(conn, server, game)?;
    Ok(content
        .iter()
        .find(|p| has_extension(&p.to_string_lossy(), DESCRIPTOR_EXTENSIONS))
        .or(content.first())
        .cloned())
}

fn has_extension(path: &str, exts: &[&str]) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Forget an install. With `delete_files`, its files (and any partial
/// downloads) are deleted too, and folders left empty under the library
/// root are removed. Never touches anything outside the install's files.
pub fn uninstall(
    conn: &Connection,
    server: ServerId,
    game: GameId,
    delete_files: bool,
) -> anyhow::Result<()> {
    if delete_files {
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut root: Option<PathBuf> = None;
        if let Some(row) = get(conn, server, game)? {
            let base = base_dir(conn, &row)?;
            paths.extend(row.files.iter().map(|f| file_path(&base, f)));
            if row.root_id.is_some() {
                root = Some(base);
            }
        }
        let mut stmt =
            conn.prepare("SELECT target_path FROM download WHERE server_id = ?1 AND game_id = ?2")?;
        let targets: Vec<String> = stmt
            .query_map(params![server.0, game.0], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for t in targets {
            paths.push(PathBuf::from(format!("{t}.part")));
            paths.push(PathBuf::from(t));
        }
        for p in &paths {
            match std::fs::remove_file(p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(anyhow::anyhow!("could not delete {}: {e}", p.display())),
            }
        }
        if let Some(root) = root {
            for p in &paths {
                remove_empty_parents(p, &root);
            }
        }
    }
    conn.execute(
        "DELETE FROM download WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game.0],
    )?;
    conn.execute(
        "DELETE FROM install WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game.0],
    )?;
    Ok(())
}

/// Remove the empty folders between `file` and `root` (exclusive), deepest first.
pub fn remove_empty_parents(file: &Path, root: &Path) {
    let mut dir = file.parent();
    while let Some(d) = dir {
        if d == root || !d.starts_with(root) {
            break;
        }
        if std::fs::remove_dir(d).is_err() {
            break; // not empty, or already gone
        }
        dir = d.parent();
    }
}

/// Check installed games against the disk: an install whose files are gone
/// (or have the wrong size) becomes `Missing`; a `Missing` install whose
/// files are back becomes `Installed` again. Returns how many became `Missing`.
pub fn verify_on_disk(conn: &Connection, server: ServerId) -> anyhow::Result<u32> {
    let mut stmt = conn.prepare(
        "SELECT game_id FROM install WHERE server_id = ?1 AND state IN ('installed', 'orphaned', 'missing')",
    )?;
    let games: Vec<i64> = stmt
        .query_map(params![server.0], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut missing = 0;
    for game in games {
        let Some(row) = get(conn, server, GameId(game))? else {
            continue;
        };
        let present = match base_dir(conn, &row) {
            Ok(base) => {
                !row.files.is_empty()
                    && row.files.iter().all(|f| {
                        std::fs::metadata(file_path(&base, f))
                            .is_ok_and(|m| m.is_file() && m.len() == f.size)
                    })
            }
            Err(_) => false,
        };
        let next = match (row.state, present) {
            (InstallState::Installed | InstallState::Orphaned, false) => {
                missing += 1;
                InstallState::Missing
            }
            (InstallState::Missing, true) => {
                let removed: bool = conn
                    .query_row(
                        "SELECT removed_at IS NOT NULL FROM game WHERE server_id = ?1 AND id = ?2",
                        params![server.0, game],
                        |r| r.get(0),
                    )
                    .optional()?
                    .unwrap_or(false);
                if removed {
                    InstallState::Orphaned
                } else {
                    InstallState::Installed
                }
            }
            _ => continue,
        };
        conn.execute(
            "UPDATE install SET state = ?3 WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, game, next.as_str()],
        )?;
    }
    Ok(missing)
}

/// Make a server-supplied relative path safe to join under a folder: `/` and
/// `\` separate parts, empty, `.` and `..` parts are dropped, and characters
/// Windows cannot store are replaced with `_` there.
pub fn safe_rel_path(raw: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in raw.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            continue;
        }
        out.push(safe_component(part));
    }
    out
}

/// One path component made safe for the local file system.
pub fn safe_component(part: &str) -> String {
    let cleaned: String = part
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' => '_',
            c if cfg!(windows)
                && (matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control()) =>
            {
                '_'
            }
            c => c,
        })
        .collect();
    let trimmed = if cfg!(windows) {
        cleaned.trim_end_matches(['.', ' ']).to_owned()
    } else {
        cleaned
    };
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "_".into()
    } else {
        trimmed
    }
}

/// A path as stored in the database: relative, with `/` separators.
pub fn to_db_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
