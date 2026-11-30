//! Library folders (`library_root`, design 02 §2.5).

use std::path::Path;

use rd_model::RootId;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::now;

/// A library folder games are installed into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RootRow {
    pub id: i64,
    pub path: String,
    pub label: Option<String>,
}

/// Every library folder, oldest first.
pub fn list(conn: &Connection) -> anyhow::Result<Vec<RootRow>> {
    let mut stmt = conn.prepare_cached("SELECT id, path, label FROM library_root ORDER BY id")?;
    Ok(stmt
        .query_map([], |r| {
            Ok(RootRow {
                id: r.get(0)?,
                path: r.get(1)?,
                label: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

/// One library folder by id.
pub fn get(conn: &Connection, id: RootId) -> anyhow::Result<Option<RootRow>> {
    Ok(conn
        .query_row(
            "SELECT id, path, label FROM library_root WHERE id = ?1",
            params![id.0],
            |r| {
                Ok(RootRow {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    label: r.get(2)?,
                })
            },
        )
        .optional()?)
}

/// Add a library folder; adding the same path again returns the existing id.
/// Trailing separators are ignored (`/games/` is `/games`).
pub fn add(conn: &Connection, path: &str) -> anyhow::Result<RootId> {
    let path = normalize(path);
    anyhow::ensure!(!path.is_empty(), "a library folder needs a path");
    conn.execute(
        "INSERT OR IGNORE INTO library_root (path, created_at) VALUES (?1, ?2)",
        params![path, now()],
    )?;
    let id: i64 = conn.query_row(
        "SELECT id FROM library_root WHERE path = ?1",
        params![path],
        |r| r.get(0),
    )?;
    Ok(RootId(id))
}

/// The folder to install into when the user has not picked one: the default
/// folder (added, and created on disk, if there are no folders yet); if the
/// user has folders but not the default one, the first of theirs.
pub fn ensure_default(conn: &Connection, default_dir: &Path) -> anyhow::Result<RootId> {
    let default = normalize(&default_dir.to_string_lossy());
    let roots = list(conn)?;
    if let Some(r) = roots.iter().find(|r| r.path == default) {
        return Ok(RootId(r.id));
    }
    if let Some(first) = roots.first() {
        return Ok(RootId(first.id));
    }
    if let Err(e) = std::fs::create_dir_all(default_dir) {
        tracing::warn!(error = %e, "could not create the default library folder");
    }
    add(conn, &default)
}

/// Free space for this user on the volume holding `path`, in bytes. A path
/// that does not exist yet is measured at its nearest existing parent.
pub fn free_bytes(path: &Path) -> anyhow::Result<u64> {
    let mut probe = path;
    while !probe.exists() {
        probe = probe
            .parent()
            .ok_or_else(|| anyhow::anyhow!("no existing folder above {}", path.display()))?;
        if probe.as_os_str().is_empty() {
            probe = Path::new(".");
        }
    }
    os_free_bytes(probe)
}

fn normalize(path: &str) -> String {
    let trimmed = path.trim();
    let stripped = trimmed.trim_end_matches(['/', '\\']);
    if stripped.is_empty() && !trimmed.is_empty() {
        // The file-system root itself.
        trimmed[..1].to_owned()
    } else if stripped.ends_with(':') {
        // A Windows drive root (`D:\`).
        format!("{stripped}\\")
    } else {
        stripped.to_owned()
    }
}

#[cfg(unix)]
fn os_free_bytes(path: &Path) -> anyhow::Result<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes())?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a valid NUL-terminated string and `stat` is a
    // properly sized, writable `statvfs`.
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    #[allow(clippy::unnecessary_cast)] // the field types differ between platforms
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}

#[cfg(windows)]
fn os_free_bytes(path: &Path) -> anyhow::Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::PCWSTR;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free: u64 = 0;
    // SAFETY: `wide` is NUL-terminated and outlives the call; `free` is a
    // valid out pointer.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None)? };
    Ok(free)
}

#[cfg(not(any(unix, windows)))]
fn os_free_bytes(_path: &Path) -> anyhow::Result<u64> {
    Ok(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_is_idempotent_by_path() {
        let conn = rd_db::open_in_memory().unwrap();
        let a = add(&conn, "/games").unwrap();
        assert_eq!(add(&conn, "/games/").unwrap(), a);
        let b = add(&conn, "/sd/games").unwrap();
        assert_ne!(a, b);
        assert!(add(&conn, "  ").is_err());
        let all = list(&conn).unwrap();
        assert_eq!(
            all.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["/games", "/sd/games"]
        );
        assert_eq!(get(&conn, b).unwrap().unwrap().path, "/sd/games");
        assert_eq!(normalize("/"), "/");
        assert_eq!(normalize("D:\\"), "D:\\");
        assert_eq!(normalize("D:\\Games\\"), "D:\\Games");
    }

    #[test]
    fn ensure_default_adds_and_creates_the_default_once() {
        let dir = tempfile::tempdir().unwrap();
        let default = dir.path().join("RommDeck").join("Library");
        let conn = rd_db::open_in_memory().unwrap();
        let id = ensure_default(&conn, &default).unwrap();
        assert!(default.is_dir());
        assert_eq!(ensure_default(&conn, &default).unwrap(), id);
        assert_eq!(list(&conn).unwrap().len(), 1);

        // A user with only their own folder keeps using it.
        let conn = rd_db::open_in_memory().unwrap();
        let sd = add(&conn, "/sd/games").unwrap();
        assert_eq!(ensure_default(&conn, &default).unwrap(), sd);
    }

    #[test]
    fn measures_free_space_at_the_nearest_existing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let free = free_bytes(dir.path()).unwrap();
        assert!(free > 0);
        let deeper = free_bytes(&dir.path().join("not/yet/created")).unwrap();
        // Same volume; other processes may write in between, so allow slack.
        assert!(deeper.abs_diff(free) < 512 << 20);
    }
}
