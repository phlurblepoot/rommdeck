//! The single writer (design 03 §3.2 rules 2–3, §3.18): the only code that
//! puts save bytes on disk.
//!
//! Every write:
//! 1. reads the unit currently on disk (an unreadable location aborts);
//! 2. backs those bytes up into the vault, unless the line already holds them;
//! 3. stages every file as a temp file next to its target, then renames them
//!    into place (atomic per file);
//! 4. re-reads and re-hashes the unit and compares it with the expected hash;
//! 5. on any failure, puts the original files back and reports whether that
//!    worked. The original bytes are in the vault either way.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use rd_db::rusqlite::Connection;
use rd_model::SaveSource;

use crate::error::{Result, SyncError};
use crate::hash::HashCache;
use crate::unit::{self, UnitBytes, UnitLayout};
use crate::vault::{self, LineKey, NewVersion, SaveVersion, Vault};

/// File operations the writer uses, so tests can inject failures.
pub trait FsOps: Send + Sync {
    /// Write `bytes` to a new temp file next to `target`, synced to disk.
    fn write_temp(&self, target: &Path, bytes: &[u8]) -> io::Result<PathBuf>;
    /// Atomically replace `to` with `from`.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// The real file system.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealFs;

impl FsOps for RealFs {
    fn write_temp(&self, target: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
        let dir = target
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target has no parent"))?;
        fs::create_dir_all(dir)?;
        let name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tmp = dir.join(format!(
            ".{name}.rommdeck-{}.tmp",
            uuid::Uuid::new_v4().simple()
        ));
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(tmp)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// Who is writing, for the backup version's metadata.
#[derive(Debug, Clone)]
pub struct WriteContext {
    pub device_id: String,
    pub now: DateTime<Utc>,
}

/// What a write did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteReport {
    /// The disk already held exactly these bytes; nothing was written.
    pub unchanged: bool,
    /// The version holding the bytes that were on disk before (a new backup
    /// row, or the existing version that already held them).
    pub previous: Option<SaveVersion>,
}

#[derive(Clone)]
pub struct SaveWriter {
    fs: Arc<dyn FsOps>,
}

impl Default for SaveWriter {
    fn default() -> Self {
        Self::new(Arc::new(RealFs))
    }
}

impl std::fmt::Debug for SaveWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SaveWriter").finish_non_exhaustive()
    }
}

/// A file touched by a write and what it held before (`None`: did not exist).
struct Original {
    path: PathBuf,
    bytes: Option<Vec<u8>>,
}

impl SaveWriter {
    pub fn new(fs: Arc<dyn FsOps>) -> Self {
        Self { fs }
    }

    /// Back up whatever is on disk at `layout` into `line`, unless the line
    /// already holds those bytes. Returns the version holding them.
    pub fn backup(
        &self,
        conn: &Connection,
        vault: &Vault,
        line: &LineKey,
        layout: &UnitLayout,
        ctx: &WriteContext,
    ) -> Result<Option<SaveVersion>> {
        let Some(current) = unit::collect(layout)? else {
            return Ok(None);
        };
        self.backup_bytes(conn, vault, line, &current, ctx)
            .map(Some)
    }

    fn backup_bytes(
        &self,
        conn: &Connection,
        vault: &Vault,
        line: &LineKey,
        current: &UnitBytes,
        ctx: &WriteContext,
    ) -> Result<SaveVersion> {
        if let Some(v) = vault::find_by_hash(conn, line, &current.content_hash)? {
            // The vault already holds them; make sure the blob is really there.
            if vault.load(&v).is_ok() {
                return Ok(v);
            }
        }
        let parent = vault::head(conn, line)?.map(|h| h.id);
        vault.insert(
            conn,
            line,
            current,
            &NewVersion {
                source: SaveSource::Adopted,
                created_at: ctx.now,
                origin_device: Some(ctx.device_id.clone()),
                session_id: None,
                // Not known to be on the server: kept until it is.
                dirty: true,
                parent_id: parent,
                server_ref: None,
                note: Some("backup before overwrite".into()),
                head: false,
            },
        )
    }

    /// Replace the unit at `layout` with `unit`. Backs up first, verifies after,
    /// rolls back on failure.
    pub fn write(
        &self,
        conn: &Connection,
        vault: &Vault,
        line: &LineKey,
        layout: &UnitLayout,
        new: &UnitBytes,
        ctx: &WriteContext,
    ) -> Result<WriteReport> {
        // 1. What is there now. Unreadable aborts before anything is touched.
        let current = unit::collect(layout)?;
        if let Some(cur) = &current
            && cur.content_hash == new.content_hash
        {
            let previous = vault::find_by_hash(conn, line, &cur.content_hash)?;
            return Ok(WriteReport {
                unchanged: true,
                previous,
            });
        }
        // 2. Back up first.
        let previous = match &current {
            Some(cur) => Some(self.backup_bytes(conn, vault, line, cur, ctx)?),
            None => None,
        };
        // 3. Plan, capture originals, stage, commit.
        let plan = unit::plan_restore(layout, &new.bytes)?;
        let mut originals = Vec::new();
        for path in plan
            .writes
            .iter()
            .map(|(p, _)| p)
            .chain(plan.removals.iter())
        {
            let bytes = match fs::read(path) {
                Ok(b) => Some(b),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(SyncError::Unreadable(format!("{}: {e}", path.display()))),
            };
            originals.push(Original {
                path: path.clone(),
                bytes,
            });
        }
        let cache = HashCache::new(conn);
        let result = self.apply(&plan).and_then(|()| {
            for o in &originals {
                let _ = cache.forget(&o.path);
            }
            // 4. Verify.
            let after = unit::collect(layout)?;
            match after {
                Some(a) if a.content_hash == new.content_hash => Ok(()),
                Some(a) => Err(SyncError::HashMismatch {
                    expected: new.content_hash.clone(),
                    actual: a.content_hash,
                }),
                None => Err(SyncError::HashMismatch {
                    expected: new.content_hash.clone(),
                    actual: "<absent>".into(),
                }),
            }
        });
        match result {
            Ok(()) => Ok(WriteReport {
                unchanged: false,
                previous,
            }),
            Err(e) => {
                let rolled_back = self.rollback(&originals);
                for o in &originals {
                    let _ = cache.forget(&o.path);
                }
                tracing::warn!(error = %e, rolled_back, "save write failed");
                Err(SyncError::WriteFailed {
                    reason: e.to_string(),
                    rolled_back,
                })
            }
        }
    }

    /// Remove the unit from disk (following a server-side deletion), after
    /// backing it up into the vault.
    pub fn remove(
        &self,
        conn: &Connection,
        vault: &Vault,
        line: &LineKey,
        layout: &UnitLayout,
        ctx: &WriteContext,
    ) -> Result<Option<SaveVersion>> {
        let Some(current) = unit::collect(layout)? else {
            return Ok(None);
        };
        let kept = self.backup_bytes(conn, vault, line, &current, ctx)?;
        let paths: Vec<PathBuf> = match layout {
            UnitLayout::File(p) => vec![p.clone()],
            // Restoring an empty unit removes every file of the unit.
            _ => unit::plan_restore(layout, &unit::build_zip(&[])?)?.removals,
        };
        let mut originals = Vec::new();
        for p in &paths {
            if let Ok(b) = fs::read(p) {
                originals.push(Original {
                    path: p.clone(),
                    bytes: Some(b),
                });
            }
        }
        for o in &originals {
            if let Err(e) = self.fs.remove(&o.path) {
                let rolled_back = self.rollback(&originals);
                return Err(SyncError::WriteFailed {
                    reason: e.to_string(),
                    rolled_back,
                });
            }
        }
        Ok(Some(kept))
    }

    fn apply(&self, plan: &unit::RestorePlan) -> Result<()> {
        let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (target, bytes) in &plan.writes {
            match self.fs.write_temp(target, bytes) {
                Ok(tmp) => staged.push((tmp, target.clone())),
                Err(e) => {
                    for (tmp, _) in &staged {
                        let _ = fs::remove_file(tmp);
                    }
                    return Err(e.into());
                }
            }
        }
        let mut i = 0;
        while i < staged.len() {
            let (tmp, target) = &staged[i];
            if let Err(e) = self.fs.rename(tmp, target) {
                for (tmp, _) in &staged[i..] {
                    let _ = fs::remove_file(tmp);
                }
                return Err(e.into());
            }
            i += 1;
        }
        for p in &plan.removals {
            self.fs.remove(p)?;
        }
        Ok(())
    }

    /// Put every touched file back as it was. Returns whether that worked.
    fn rollback(&self, originals: &[Original]) -> bool {
        let mut ok = true;
        for o in originals {
            let res = match &o.bytes {
                Some(bytes) => self
                    .fs
                    .write_temp(&o.path, bytes)
                    .and_then(|tmp| self.fs.rename(&tmp, &o.path)),
                None => self.fs.remove(&o.path),
            };
            // Confirm by reading back rather than trusting the calls.
            let restored = match &o.bytes {
                Some(bytes) => fs::read(&o.path).map(|b| &b == bytes).unwrap_or(false),
                None => !o.path.exists(),
            };
            if res.is_err() || !restored {
                ok = false;
            }
        }
        ok
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::clock::{Clock, TickingClock};
    use crate::hash;
    use rd_model::{GameId, Lineage, ServerId};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Fails the `fail_rename`-th rename (1-based), and corrupts the first
    /// `corrupt_writes` temp files it writes.
    #[derive(Default)]
    pub(crate) struct FlakyFs {
        pub renames: AtomicUsize,
        pub fail_rename: usize,
        pub corrupt_writes: AtomicUsize,
    }

    /// Decrement `counter` if it is above zero; true when it was.
    fn take_one(counter: &AtomicUsize) -> bool {
        let mut current = counter.load(Ordering::SeqCst);
        while current > 0 {
            match counter.compare_exchange(current, current - 1, Ordering::SeqCst, Ordering::SeqCst)
            {
                Ok(_) => return true,
                Err(actual) => current = actual,
            }
        }
        false
    }

    impl FsOps for FlakyFs {
        fn write_temp(&self, target: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
            let corrupt = take_one(&self.corrupt_writes);
            if corrupt {
                let mut b = bytes.to_vec();
                b.push(0xFF);
                RealFs.write_temp(target, &b)
            } else {
                RealFs.write_temp(target, bytes)
            }
        }
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            let n = self.renames.fetch_add(1, Ordering::SeqCst) + 1;
            if n == self.fail_rename {
                return Err(io::Error::other("injected rename failure"));
            }
            RealFs.rename(from, to)
        }
        fn remove(&self, path: &Path) -> io::Result<()> {
            RealFs.remove(path)
        }
    }

    fn line() -> LineKey {
        LineKey::new(
            ServerId(1),
            GameId(1),
            "autosave",
            Lineage {
                emulator: "snes9x".into(),
                ext: "zip".into(),
            },
        )
    }

    fn ctx() -> WriteContext {
        WriteContext {
            device_id: "dev".into(),
            now: TickingClock::seconds().now(),
        }
    }

    #[test]
    fn write_backs_up_first_and_verifies() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path().join("vault"));
        let p = dir.path().join("saves").join("Game.srm");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"old").unwrap();
        let layout = UnitLayout::File(p.clone());
        let new = UnitBytes {
            bytes: b"new".to_vec(),
            content_hash: hash::md5_hex(b"new"),
        };
        let report = SaveWriter::default()
            .write(&conn, &vault, &line(), &layout, &new, &ctx())
            .unwrap();
        assert!(!report.unchanged);
        let prev = report.previous.unwrap();
        assert_eq!(vault.load(&prev).unwrap().bytes, b"old");
        assert_eq!(fs::read(&p).unwrap(), b"new");
        // No temp files left behind.
        assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
        // Writing the same bytes again is a no-op.
        let again = SaveWriter::default()
            .write(&conn, &vault, &line(), &layout, &new, &ctx())
            .unwrap();
        assert!(again.unchanged);
    }

    #[test]
    fn failed_rename_mid_unit_rolls_back_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path().join("vault"));
        let saves = dir.path().join("saves");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("Game.srm"), b"old srm").unwrap();
        fs::write(saves.join("Game.rtc"), b"old rtc").unwrap();
        let layout = UnitLayout::Files {
            dir: saves.clone(),
            names: vec!["Game.srm".into(), "Game.rtc".into()],
        };
        let before = unit::collect(&layout).unwrap().unwrap();
        let entries = vec![
            ("Game.rtc".to_string(), b"new rtc".to_vec()),
            ("Game.srm".to_string(), b"new srm".to_vec()),
        ];
        let new = UnitBytes {
            bytes: unit::build_zip(&entries).unwrap(),
            content_hash: hash::content_hash(&unit::build_zip(&entries).unwrap()),
        };
        // The first rename succeeds, the second fails.
        let fs_ops = Arc::new(FlakyFs {
            fail_rename: 2,
            ..Default::default()
        });
        let err = SaveWriter::new(fs_ops)
            .write(&conn, &vault, &line(), &layout, &new, &ctx())
            .unwrap_err();
        assert!(
            matches!(
                err,
                SyncError::WriteFailed {
                    rolled_back: true,
                    ..
                }
            ),
            "{err:?}"
        );
        assert_eq!(unit::collect(&layout).unwrap().unwrap(), before);
        // The original is also in the vault.
        assert!(
            vault::find_by_hash(&conn, &line(), &before.content_hash)
                .unwrap()
                .is_some()
        );
        let leftovers: Vec<_> = fs::read_dir(&saves).unwrap().collect();
        assert_eq!(leftovers.len(), 2, "temp files cleaned up");
    }

    #[test]
    fn verification_failure_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path().join("vault"));
        let p = dir.path().join("Game.srm");
        fs::write(&p, b"old").unwrap();
        let layout = UnitLayout::File(p.clone());
        let new = UnitBytes {
            bytes: b"new".to_vec(),
            content_hash: hash::md5_hex(b"new"),
        };
        // The write lands corrupted; the rollback write is clean.
        let fs_ops = Arc::new(FlakyFs {
            corrupt_writes: AtomicUsize::new(1),
            ..Default::default()
        });
        let err = SaveWriter::new(fs_ops)
            .write(&conn, &vault, &line(), &layout, &new, &ctx())
            .unwrap_err();
        assert!(
            matches!(
                err,
                SyncError::WriteFailed {
                    rolled_back: true,
                    ..
                }
            ),
            "{err:?}"
        );
        assert_eq!(fs::read(&p).unwrap(), b"old");
        assert!(
            vault::find_by_hash(&conn, &line(), &hash::md5_hex(b"old"))
                .unwrap()
                .is_some()
        );

        // When even the rollback cannot be written, the error says so; the
        // original bytes are still safe in the vault.
        let fs_ops = Arc::new(FlakyFs {
            corrupt_writes: AtomicUsize::new(2),
            ..Default::default()
        });
        let err = SaveWriter::new(fs_ops)
            .write(&conn, &vault, &line(), &layout, &new, &ctx())
            .unwrap_err();
        assert!(
            matches!(
                err,
                SyncError::WriteFailed {
                    rolled_back: false,
                    ..
                }
            ),
            "{err:?}"
        );
        assert!(
            vault::find_by_hash(&conn, &line(), &hash::md5_hex(b"old"))
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn unreadable_location_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path().join("vault"));
        // A directory where a file is expected cannot be read as a save.
        let p = dir.path().join("Game.srm");
        fs::create_dir_all(&p).unwrap();
        let new = UnitBytes {
            bytes: b"new".to_vec(),
            content_hash: hash::md5_hex(b"new"),
        };
        let err = SaveWriter::default()
            .write(
                &conn,
                &vault,
                &line(),
                &UnitLayout::File(p.clone()),
                &new,
                &ctx(),
            )
            .unwrap_err();
        assert!(matches!(err, SyncError::Unreadable(_)), "{err:?}");
        assert!(p.is_dir());
    }

    #[test]
    fn remove_keeps_the_bytes_in_the_vault() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path().join("vault"));
        let p = dir.path().join("Game.srm");
        fs::write(&p, b"keep me").unwrap();
        let kept = SaveWriter::default()
            .remove(&conn, &vault, &line(), &UnitLayout::File(p.clone()), &ctx())
            .unwrap()
            .unwrap();
        assert!(!p.exists());
        assert_eq!(vault.load(&kept).unwrap().bytes, b"keep me");
    }
}
