//! Save units: one file, several files, or a folder (design 03 §3.5–3.6).
//!
//! A single-file unit travels and is stored as its raw bytes. A multi-file or
//! folder unit travels and is stored as a **deterministic zip**: entries sorted
//! by name, every timestamp fixed at 1980-01-01 00:00, fixed permissions and
//! compression, no extra fields. The same content therefore always gives the
//! same bytes, and its content hash ([`crate::hash`]) is computed over the
//! entries, exactly like RomM's.

use std::fs;
use std::io::{self, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};

use crate::error::{Result, SyncError};
use crate::hash::{self, HashCache};

/// Whether stored unit bytes are a zip (a multi-file or folder unit), as
/// opposed to one save file's raw bytes.
pub fn looks_like_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") && read_zip(bytes).is_ok()
}

/// Where a save unit lives on disk. Paths come from the locator; this crate
/// has no emulator-specific path rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitLayout {
    /// One file, e.g. `Game.srm`.
    File(PathBuf),
    /// Several files that belong together, e.g. `Game.srm` + `Game.rtc`. The
    /// zip entry names are `names` (relative to `dir`, `/`-separated). Files
    /// that do not exist yet are simply not part of the unit.
    Files { dir: PathBuf, names: Vec<String> },
    /// A whole folder; entry names are paths relative to it, `/`-separated.
    Folder(PathBuf),
}

/// RomM 5.5's save shape (`SINGLE|MULTI|FOLDER`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitShape {
    Single,
    Multi,
    Folder,
}

impl UnitShape {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Single => "SINGLE",
            Self::Multi => "MULTI",
            Self::Folder => "FOLDER",
        }
    }
}

impl UnitLayout {
    pub fn shape(&self) -> UnitShape {
        match self {
            Self::File(_) => UnitShape::Single,
            Self::Files { .. } => UnitShape::Multi,
            Self::Folder(_) => UnitShape::Folder,
        }
    }

    /// Whether the unit travels as a zip.
    pub fn is_archive(&self) -> bool {
        !matches!(self, Self::File(_))
    }

    /// Files written to this location get these extra names removed when the
    /// incoming unit lacks them, so the disk ends up holding exactly the unit.
    fn existing_files(&self) -> Result<Vec<(String, PathBuf)>> {
        match self {
            Self::File(p) => Ok(if exists(p)? {
                vec![(file_name(p), p.clone())]
            } else {
                vec![]
            }),
            Self::Files { dir, names } => {
                let mut out = Vec::new();
                for n in names {
                    let p = join_entry(dir, n)?;
                    if exists(&p)? {
                        out.push((n.clone(), p));
                    }
                }
                Ok(out)
            }
            Self::Folder(root) => {
                if !exists(root)? {
                    return Ok(vec![]);
                }
                let mut out = Vec::new();
                walk(root, root, &mut out)?;
                Ok(out)
            }
        }
    }
}

/// A unit read from disk or the vault: the bytes as they travel and are
/// stored, and the RomM-compatible content hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitBytes {
    pub bytes: Vec<u8>,
    pub content_hash: String,
}

impl UnitBytes {
    pub fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `Ok(false)` for a missing path; an error (unreadable) for anything else
/// that stops us from knowing.
fn exists(p: &Path) -> Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(unreadable(p, e)),
    }
}

fn unreadable(p: &Path, e: io::Error) -> SyncError {
    SyncError::Unreadable(format!("{}: {e}", p.display()))
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    let rd = fs::read_dir(dir).map_err(|e| unreadable(dir, e))?;
    for entry in rd {
        let entry = entry.map_err(|e| unreadable(dir, e))?;
        let path = entry.path();
        let ft = entry.file_type().map_err(|e| unreadable(&path, e))?;
        let is_file = if ft.is_symlink() {
            // Read through symlinked files; never follow symlinked folders.
            fs::metadata(&path).map(|m| m.is_file()).unwrap_or(false)
        } else {
            ft.is_file()
        };
        if ft.is_dir() {
            walk(root, &path, out)?;
        } else if is_file {
            let rel = path
                .strip_prefix(root)
                .expect("walked under root")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel, path));
        }
    }
    Ok(())
}

/// Join a `/`-separated entry name under `dir`, refusing names that would
/// leave it (RomM's `leaves_save_folder` rules, plus Windows drive prefixes).
pub fn join_entry(dir: &Path, name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || name.contains('\0')
        || name.contains('\\')
        || name.starts_with('/')
        || (name.len() >= 2 && name.as_bytes()[1] == b':')
        || name.split('/').any(|part| part == ".." || part.is_empty())
    {
        return Err(SyncError::Invalid(format!("unsafe entry name {name:?}")));
    }
    let rel = Path::new(name);
    if rel
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(SyncError::Invalid(format!("unsafe entry name {name:?}")));
    }
    Ok(dir.join(rel))
}

fn read_file(p: &Path) -> Result<Vec<u8>> {
    fs::read(p).map_err(|e| unreadable(p, e))
}

/// Read the unit at `layout`. `Ok(None)` means there is no save there (the
/// file, or every file of the unit, is absent); an unreadable location is an
/// error, never "absent" (design 03 §3.2 rule 4).
pub fn collect(layout: &UnitLayout) -> Result<Option<UnitBytes>> {
    match layout {
        UnitLayout::File(p) => {
            if !exists(p)? {
                return Ok(None);
            }
            let bytes = read_file(p)?;
            let content_hash = hash::content_hash(&bytes);
            Ok(Some(UnitBytes {
                bytes,
                content_hash,
            }))
        }
        _ => {
            let files = layout.existing_files()?;
            if files.is_empty() {
                return Ok(None);
            }
            let mut entries = Vec::with_capacity(files.len());
            for (name, path) in files {
                entries.push((name, read_file(&path)?));
            }
            let bytes = build_zip(&entries)?;
            let content_hash = entries_hash(&entries);
            Ok(Some(UnitBytes {
                bytes,
                content_hash,
            }))
        }
    }
}

/// The content hash of the unit on disk without building it, using the hash
/// cache for unchanged files. `Ok(None)` when absent.
pub fn disk_hash(layout: &UnitLayout, cache: Option<&HashCache<'_>>) -> Result<Option<String>> {
    let md5_of = |p: &Path| -> Result<String> {
        match cache {
            Some(c) => c.md5(p).map_err(|e| unreadable(p, e)),
            None => hash::md5_file(p).map_err(|e| unreadable(p, e)),
        }
    };
    match layout {
        UnitLayout::File(p) => {
            if !exists(p)? {
                return Ok(None);
            }
            // A plain file that is itself a zip archive hashes by its entries
            // (RomM's rule), so only trust the plain MD5 when it cannot be one.
            let mut head = [0u8; 4];
            let n = fs::File::open(p)
                .and_then(|mut f| f.read(&mut head))
                .map_err(|e| unreadable(p, e))?;
            if hash::may_be_zip(&head[..n]) {
                return Ok(Some(hash::content_hash(&read_file(p)?)));
            }
            Ok(Some(md5_of(p)?))
        }
        _ => {
            let files = layout.existing_files()?;
            if files.is_empty() {
                return Ok(None);
            }
            let mut pairs = Vec::with_capacity(files.len());
            for (name, path) in files {
                pairs.push((name, md5_of(&path)?));
            }
            Ok(Some(hash::combined_hash(&pairs)))
        }
    }
}

fn entries_hash(entries: &[(String, Vec<u8>)]) -> String {
    let pairs: Vec<(&str, String)> = entries
        .iter()
        .map(|(n, b)| (n.as_str(), hash::md5_hex(b)))
        .collect();
    hash::combined_hash(&pairs)
}

/// Build a deterministic zip of `entries` (name → bytes).
pub fn build_zip(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut sorted: Vec<&(String, Vec<u8>)> = entries.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(6))
        .last_modified_time(zip::DateTime::DEFAULT)
        .unix_permissions(0o644)
        .large_file(false);
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in sorted {
        w.start_file(name.as_str(), opts)?;
        w.write_all(bytes)?;
    }
    Ok(w.finish()?.into_inner())
}

/// The file entries of a unit zip, refusing unsafe names and symlinks.
pub fn read_zip(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut out = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name()?.into_owned();
        if entry.is_dir() || name.ends_with('/') {
            continue;
        }
        if entry.is_symlink() {
            return Err(SyncError::Invalid(format!("symlink entry {name:?}")));
        }
        join_entry(Path::new(""), &name)?;
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf)?;
        out.push((name, buf));
    }
    Ok(out)
}

/// What restoring a unit to `layout` must do: the files to write (path →
/// bytes) and the existing files to remove because the unit lacks them.
#[derive(Debug, Default)]
pub struct RestorePlan {
    pub writes: Vec<(PathBuf, Vec<u8>)>,
    pub removals: Vec<PathBuf>,
}

/// Plan the restore of `unit` (bytes as stored in the vault) to `layout`.
pub fn plan_restore(layout: &UnitLayout, unit: &[u8]) -> Result<RestorePlan> {
    match layout {
        UnitLayout::File(p) => Ok(RestorePlan {
            writes: vec![(p.clone(), unit.to_vec())],
            removals: vec![],
        }),
        UnitLayout::Files { dir, names } => {
            let entries = read_zip(unit)?;
            for (n, _) in &entries {
                if !names.contains(n) {
                    return Err(SyncError::Invalid(format!(
                        "the unit has an entry {n:?} this save location does not use"
                    )));
                }
            }
            let mut plan = RestorePlan::default();
            for (n, b) in entries {
                plan.writes.push((join_entry(dir, &n)?, b));
            }
            for (n, p) in layout.existing_files()? {
                if !plan.writes.iter().any(|(w, _)| *w == p) {
                    let _ = n;
                    plan.removals.push(p);
                }
            }
            Ok(plan)
        }
        UnitLayout::Folder(root) => {
            let entries = read_zip(unit)?;
            let mut plan = RestorePlan::default();
            for (n, b) in entries {
                plan.writes.push((join_entry(root, &n)?, b));
            }
            for (_, p) in layout.existing_files()? {
                if !plan.writes.iter().any(|(w, _)| *w == p) {
                    plan.removals.push(p);
                }
            }
            Ok(plan)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_file_unit_is_raw_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Game.srm");
        let layout = UnitLayout::File(p.clone());
        assert_eq!(collect(&layout).unwrap(), None);
        fs::write(&p, b"sram").unwrap();
        let u = collect(&layout).unwrap().unwrap();
        assert_eq!(u.bytes, b"sram");
        assert_eq!(u.content_hash, hash::md5_hex(b"sram"));
        assert_eq!(disk_hash(&layout, None).unwrap(), Some(u.content_hash));
    }

    #[test]
    fn multi_file_unit_zip_is_deterministic_and_hashes_by_entries() {
        let dir = tempfile::tempdir().unwrap();
        let layout = UnitLayout::Files {
            dir: dir.path().to_path_buf(),
            names: vec!["Game.srm".into(), "Game.rtc".into()],
        };
        fs::write(dir.path().join("Game.srm"), b"battery").unwrap();
        fs::write(dir.path().join("Game.rtc"), b"clock").unwrap();
        let a = collect(&layout).unwrap().unwrap();
        // Touch the files: new mtimes, same content.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(dir.path().join("Game.rtc"), b"clock").unwrap();
        fs::write(dir.path().join("Game.srm"), b"battery").unwrap();
        let b = collect(&layout).unwrap().unwrap();
        assert_eq!(
            a.bytes, b.bytes,
            "same content must give the same zip bytes"
        );
        // The stored zip hashes (RomM's way) to the unit's content hash.
        assert_eq!(hash::content_hash(&a.bytes), a.content_hash);
        assert_eq!(
            a.content_hash,
            hash::combined_hash(&[
                ("Game.rtc", hash::md5_hex(b"clock")),
                ("Game.srm", hash::md5_hex(b"battery")),
            ])
        );
        assert_eq!(
            disk_hash(&layout, None).unwrap(),
            Some(a.content_hash.clone())
        );
        // Entries come back in sorted order with their bytes.
        let entries = read_zip(&a.bytes).unwrap();
        assert_eq!(
            entries,
            vec![
                ("Game.rtc".to_string(), b"clock".to_vec()),
                ("Game.srm".to_string(), b"battery".to_vec())
            ]
        );
    }

    #[test]
    fn folder_unit_uses_relative_slash_names() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ULUS10000");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("DATA.BIN"), b"d").unwrap();
        fs::write(root.join("sub").join("ICON0.PNG"), b"i").unwrap();
        let layout = UnitLayout::Folder(root.clone());
        let u = collect(&layout).unwrap().unwrap();
        let names: Vec<String> = read_zip(&u.bytes)
            .unwrap()
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, vec!["DATA.BIN", "sub/ICON0.PNG"]);
        assert_eq!(hash::content_hash(&u.bytes), u.content_hash);
    }

    #[test]
    fn restore_plan_removes_files_the_unit_lacks() {
        let dir = tempfile::tempdir().unwrap();
        let layout = UnitLayout::Files {
            dir: dir.path().to_path_buf(),
            names: vec!["Game.srm".into(), "Game.rtc".into()],
        };
        fs::write(dir.path().join("Game.srm"), b"old").unwrap();
        fs::write(dir.path().join("Game.rtc"), b"old clock").unwrap();
        let unit = build_zip(&[("Game.srm".into(), b"new".to_vec())]).unwrap();
        let plan = plan_restore(&layout, &unit).unwrap();
        assert_eq!(
            plan.writes,
            vec![(dir.path().join("Game.srm"), b"new".to_vec())]
        );
        assert_eq!(plan.removals, vec![dir.path().join("Game.rtc")]);
    }

    #[test]
    fn unsafe_entry_names_are_refused() {
        for bad in ["../x", "/etc/x", "a/../../x", "C:x", "a\\b", ""] {
            assert!(join_entry(Path::new("/tmp"), bad).is_err(), "{bad}");
        }
        assert!(join_entry(Path::new("/tmp"), "a/b.srm").is_ok());
        let unit = build_zip(&[("../evil".into(), b"x".to_vec())]).unwrap();
        assert!(read_zip(&unit).is_err());
    }
}
