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
    if let Some(existing) = find_normalized(conn, &path)? {
        return Ok(existing);
    }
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
/// folder (added, and created on disk, if there are no usable folders yet);
/// if the user has usable folders but not the default one, the first of theirs.
/// `usable` says whether emulators can read a folder: on Android, a folder in
/// an app's private storage (left by an earlier build) is never chosen.
pub fn ensure_default(
    conn: &Connection,
    default_dir: &Path,
    usable: &dyn Fn(&Path) -> bool,
) -> anyhow::Result<RootId> {
    let default = normalize(&default_dir.to_string_lossy());
    if let Some(existing) = find_normalized(conn, &default)? {
        return Ok(existing);
    }
    let roots = list(conn)?;
    if let Some(first) = roots.iter().find(|r| usable(Path::new(&r.path))) {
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

/// The root whose path equals `normalized` once normalized itself. Rows saved
/// before normalization covered separators are rewritten in place.
fn find_normalized(conn: &Connection, normalized: &str) -> anyhow::Result<Option<RootId>> {
    let Some(row) = list(conn)?
        .into_iter()
        .find(|r| normalize(&r.path) == normalized)
    else {
        return Ok(None);
    };
    if row.path != normalized {
        conn.execute(
            "UPDATE library_root SET path = ?1 WHERE id = ?2",
            params![normalized, row.id],
        )?;
    }
    Ok(Some(RootId(row.id)))
}

fn normalize(path: &str) -> String {
    let trimmed = path.trim();
    // Windows paths (a drive letter or any backslash) use one separator, so the
    // same folder typed as `C:\Games/Library` and `C:\Games\Library` is one root.
    let is_windows = trimmed.contains('\\')
        || (trimmed.len() >= 2
            && trimmed.as_bytes()[1] == b':'
            && trimmed.as_bytes()[0].is_ascii_alphabetic());
    let unified;
    let trimmed = if is_windows {
        unified = trimmed.replace('/', "\\");
        unified.as_str()
    } else {
        trimmed
    };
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
    fn windows_paths_with_mixed_separators_are_one_root() {
        let conn = rd_db::open_in_memory().unwrap();
        // Saved by an older build that joined the default folder with `/`.
        conn.execute(
            "INSERT INTO library_root (path, created_at) VALUES ('C:\\Users\\someone\\Documents/RommDeck/Library', 'x')",
            [],
        )
        .unwrap();
        let id = ensure_default(
            &conn,
            Path::new(r"C:\Users\someone\Documents\RommDeck\Library"),
            &|_| true,
        )
        .unwrap();
        let roots = list(&conn).unwrap();
        assert_eq!(roots.len(), 1, "no duplicate root");
        assert_eq!(roots[0].id, id.0);
        assert_eq!(
            roots[0].path,
            r"C:\Users\someone\Documents\RommDeck\Library"
        );
        assert_eq!(
            add(&conn, "C:/Users/someone/Documents/RommDeck/Library/").unwrap(),
            id
        );
        assert_eq!(normalize("D:/"), r"D:\");
        assert_eq!(normalize("/home/someone/Games/"), "/home/someone/Games");
    }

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
        let id = ensure_default(&conn, &default, &|_| true).unwrap();
        assert!(default.is_dir());
        assert_eq!(ensure_default(&conn, &default, &|_| true).unwrap(), id);
        assert_eq!(list(&conn).unwrap().len(), 1);

        // A user with only their own folder keeps using it.
        let conn = rd_db::open_in_memory().unwrap();
        let sd = add(&conn, "/sd/games").unwrap();
        assert_eq!(ensure_default(&conn, &default, &|_| true).unwrap(), sd);
    }

    #[test]
    fn ensure_default_skips_folders_emulators_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let default = dir.path().join("shared").join("RommDeck").join("Library");
        let conn = rd_db::open_in_memory().unwrap();
        // An earlier build used the app's private folder as the default.
        let private = add(&conn, "/data/user/0/app/app_flutter/RommDeck/Library").unwrap();
        let usable = |p: &Path| !p.starts_with("/data");
        let id = ensure_default(&conn, &default, &usable).unwrap();
        assert_ne!(id, private, "the private folder is never chosen");
        assert!(default.is_dir());
        assert_eq!(
            get(&conn, id).unwrap().unwrap().path,
            normalize(&default.to_string_lossy())
        );
        // A usable folder of the user's own still wins over creating the default.
        let conn = rd_db::open_in_memory().unwrap();
        add(&conn, "/data/user/0/app/app_flutter/RommDeck/Library").unwrap();
        let sd = add(&conn, "/storage/1234-ABCD/Games").unwrap();
        assert_eq!(ensure_default(&conn, &default, &usable).unwrap(), sd);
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
