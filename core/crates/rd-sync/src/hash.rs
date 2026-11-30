//! The one hasher (design 03 §3.2 rule 2, §3.8).
//!
//! # The RomM-compatible content hash
//!
//! RomM stores a `content_hash` for every save (`Save.content_hash`). It is
//! computed by `hash_save_content` in
//! `backend/handler/filesystem/assets_handler.py`:
//!
//! * If the bytes are a zip archive, the hash is built from the archive's
//!   **entries**, not its bytes:
//!   1. take every entry name (`ZipFile.namelist()`), drop directory entries
//!      (names ending in `/`), and sort the names (Python `sorted`, which for
//!      `str` is code-point order, the same as Rust's byte order on UTF-8);
//!   2. for each entry, the lowercase hex MD5 of its decompressed bytes;
//!   3. the lines `"<entry name>:<entry md5>"`, joined with `"\n"`, with **no
//!      trailing newline**;
//!   4. the lowercase hex MD5 of that string encoded as UTF-8.
//!
//!   An archive with no file entries therefore hashes to `md5("")`.
//! * Otherwise the hash is the lowercase hex MD5 of the bytes.
//!
//! "Is a zip" follows RomM: `zipfile.is_zipfile` (an end-of-central-directory
//! record can be found), and since RomM 5.5 also that the archive's entries
//! start at the first byte (`_starts_at_first_byte`), so bytes that merely end
//! in an archive are hashed as plain bytes. RomM 5.4.1 only checks
//! `is_zipfile`; the zips RommDeck builds start at byte 0, so both versions
//! agree on them.
//!
//! The same rules give the hash of a multi-file unit straight from disk, without
//! building the zip: [`combined_hash`] over `(entry name, md5)` pairs.

use std::fs::File;
use std::io::{self, Cursor, Read};
use std::path::Path;

use md5::{Digest, Md5};
use sha1::Sha1;

/// MD5 of nothing: the content hash of a zip with no file entries.
pub const EMPTY_MD5: &str = "d41d8cd98f00b204e9800998ecf8427e";

/// Lowercase hex MD5 of `bytes`.
pub fn md5_hex(bytes: &[u8]) -> String {
    hex::encode(Md5::digest(bytes))
}

/// Lowercase hex SHA-1 of `bytes`.
pub fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

/// Lowercase hex MD5 of a file, streamed.
pub fn md5_file(path: &Path) -> io::Result<String> {
    let mut hasher = Md5::new();
    stream_into(path, |chunk| hasher.update(chunk))?;
    Ok(hex::encode(hasher.finalize()))
}

/// Lowercase hex SHA-1 of a file, streamed.
pub fn sha1_file(path: &Path) -> io::Result<String> {
    let mut hasher = Sha1::new();
    stream_into(path, |chunk| hasher.update(chunk))?;
    Ok(hex::encode(hasher.finalize()))
}

fn stream_into(path: &Path, mut sink: impl FnMut(&[u8])) -> io::Result<()> {
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        sink(&buf[..n]);
    }
}

/// RomM's combined hash of a multi-file unit: MD5 of the sorted
/// `"<name>:<md5>"` lines joined by `"\n"` (no trailing newline).
///
/// `entries` are `(entry name, lowercase hex md5 of the entry)`. Names use `/`
/// as the separator, exactly as they appear (or would appear) in the zip.
pub fn combined_hash<N: AsRef<str>, H: AsRef<str>>(entries: &[(N, H)]) -> String {
    let mut lines: Vec<(&str, &str)> = entries
        .iter()
        .map(|(n, h)| (n.as_ref(), h.as_ref()))
        .collect();
    lines.sort_by(|a, b| a.0.cmp(b.0));
    let joined = lines
        .iter()
        .map(|(n, h)| format!("{n}:{h}"))
        .collect::<Vec<_>>()
        .join("\n");
    md5_hex(joined.as_bytes())
}

/// The hash of a zip archive's contents, or `None` when the bytes are not an
/// archive by RomM's rules (see the module docs).
pub fn zip_content_hash(bytes: &[u8]) -> Option<String> {
    let entries = zip_entry_hashes(bytes)?;
    Some(combined_hash(&entries))
}

/// `(name, md5)` of each file entry of a zip that RomM would treat as an
/// archive, or `None` when it would not, or when the archive cannot be read.
pub fn zip_entry_hashes(bytes: &[u8]) -> Option<Vec<(String, String)>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    if !starts_at_first_byte(&mut archive, bytes) {
        return None;
    }
    let mut out = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).ok()?;
        let name = entry.name().ok()?.into_owned();
        if name.ends_with('/') {
            continue;
        }
        let mut hasher = Md5::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        out.push((name, hex::encode(hasher.finalize())));
    }
    Some(out)
}

/// RomM 5.5's `_starts_at_first_byte`: the archive's entries begin at byte 0
/// (for an empty archive, its directory does).
fn starts_at_first_byte(archive: &mut zip::ZipArchive<Cursor<&[u8]>>, bytes: &[u8]) -> bool {
    if archive.offset() != 0 {
        return false;
    }
    if archive.is_empty() {
        return bytes.starts_with(b"PK\x05\x06");
    }
    (0..archive.len()).any(|i| {
        archive
            .by_index_raw(i)
            .map(|e| e.header_start() == 0)
            .unwrap_or(false)
    })
}

/// RomM's `content_hash` of a save's bytes: the zip contents hash when the
/// bytes are an archive, else the MD5 of the bytes.
///
/// RomM stores no hash at all for bytes that look like an archive but cannot be
/// read; RommDeck falls back to the plain MD5 there so it always has a key.
pub fn content_hash(bytes: &[u8]) -> String {
    zip_content_hash(bytes).unwrap_or_else(|| md5_hex(bytes))
}

/// Whether a file might be a zip archive by RomM's rules (it starts with a zip
/// signature). Used to decide when a cached plain MD5 is also the content hash.
pub fn may_be_zip(head: &[u8]) -> bool {
    head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06")
}

/// Hash cache over the `hash_cache` table, keyed by (path, size, mtime), so
/// unchanged saves are not re-read (design 03 §3.8).
pub struct HashCache<'c> {
    conn: &'c rusqlite::Connection,
}

/// A file's size and modification time, the hash cache's validity key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub size: u64,
    pub mtime_ns: i64,
}

impl FileStamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        let meta = std::fs::metadata(path)?;
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
            .unwrap_or(0);
        Ok(Self {
            size: meta.len(),
            mtime_ns,
        })
    }
}

use rd_db::rusqlite;

impl<'c> HashCache<'c> {
    pub fn new(conn: &'c rusqlite::Connection) -> Self {
        Self { conn }
    }

    /// The cached MD5 of `path` if its size and mtime still match.
    pub fn lookup(&self, path: &Path, stamp: FileStamp) -> rusqlite::Result<Option<String>> {
        use rusqlite::OptionalExtension;
        let key = path.to_string_lossy();
        self.conn
            .query_row(
                "SELECT md5 FROM hash_cache WHERE path = ?1 AND size = ?2 AND mtime_ns = ?3",
                rusqlite::params![key, stamp.size as i64, stamp.mtime_ns],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()
            .map(Option::flatten)
    }

    /// Record the MD5 (and optionally SHA-1) of `path` at `stamp`.
    pub fn store(
        &self,
        path: &Path,
        stamp: FileStamp,
        md5: &str,
        sha1: Option<&str>,
    ) -> rusqlite::Result<()> {
        let key = path.to_string_lossy();
        self.conn.execute(
            "INSERT INTO hash_cache (path, size, mtime_ns, md5, sha1) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(path) DO UPDATE SET size = excluded.size, mtime_ns = excluded.mtime_ns,
                 md5 = excluded.md5, sha1 = excluded.sha1, crc32 = NULL",
            rusqlite::params![key, stamp.size as i64, stamp.mtime_ns, md5, sha1],
        )?;
        Ok(())
    }

    /// Forget `path` (after RommDeck itself rewrote it).
    pub fn forget(&self, path: &Path) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM hash_cache WHERE path = ?1",
            [path.to_string_lossy()],
        )?;
        Ok(())
    }

    /// The MD5 of `path`, from the cache when its (size, mtime) are unchanged,
    /// else computed and cached. Cache errors never fail the hash.
    pub fn md5(&self, path: &Path) -> io::Result<String> {
        let stamp = FileStamp::of(path)?;
        if let Ok(Some(hit)) = self.lookup(path, stamp) {
            return Ok(hit);
        }
        let md5 = md5_file(path)?;
        // Only cache when the file did not change while it was read.
        if FileStamp::of(path).ok() == Some(stamp) {
            let _ = self.store(path, stamp, &md5, None);
        }
        Ok(md5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn md5_and_sha1_known_vectors() {
        assert_eq!(md5_hex(b""), EMPTY_MD5);
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"The quick brown fox jumps over the lazy dog"),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn plain_bytes_hash_to_their_md5() {
        let srm = vec![0xAAu8; 8192];
        assert_eq!(content_hash(&srm), md5_hex(&srm));
    }

    /// Documents exactly how RomM's zip hash is built, with a hand-computed
    /// vector: two entries given out of order, plus a directory entry.
    #[test]
    fn zip_hash_is_md5_of_sorted_name_md5_lines_without_trailing_newline() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            // Written in reverse order on purpose: the hash sorts by name.
            w.start_file("Game.srm", opts).unwrap();
            w.write_all(b"save bytes").unwrap();
            w.add_directory("sub/", opts).unwrap();
            w.start_file("Game.rtc", opts).unwrap();
            w.write_all(b"clock").unwrap();
            w.finish().unwrap();
        }
        let bytes = buf.into_inner();

        // md5("clock") and md5("save bytes"), by an independent definition.
        let rtc = md5_hex(b"clock");
        let srm = md5_hex(b"save bytes");
        assert_eq!(rtc, "05531b19bb846b18c09f979eeb429ad3");
        assert_eq!(srm, "26f70d411e81c0d89c276cfac85ecee8");
        let expected_text = format!("Game.rtc:{rtc}\nGame.srm:{srm}");
        assert!(!expected_text.ends_with('\n'));
        let expected = md5_hex(expected_text.as_bytes());
        // Computed with Python 3 (hashlib), independently of this crate.
        assert_eq!(expected, "6684aead6127c5876bc5ff5dc36e343c");

        assert_eq!(zip_content_hash(&bytes).as_deref(), Some(expected.as_str()));
        assert_eq!(content_hash(&bytes), expected);
        // The zip's own bytes hash differently: the hash is over entries.
        assert_ne!(content_hash(&bytes), md5_hex(&bytes));
        // And the same entries give the same hash without any zip.
        assert_eq!(
            combined_hash(&[("Game.srm", srm.as_str()), ("Game.rtc", rtc.as_str())]),
            expected
        );
    }

    #[test]
    fn zip_hash_fixed_vector() {
        // Fixed vector, computed once with Python 3:
        //   import hashlib
        //   a = hashlib.md5(b"A").hexdigest(); b = hashlib.md5(b"B").hexdigest()
        //   hashlib.md5(f"a.bin:{a}\nb.bin:{b}".encode()).hexdigest()
        let a = md5_hex(b"A");
        let b = md5_hex(b"B");
        assert_eq!(a, "7fc56270e7a70fa81a5935b72eacbe29");
        assert_eq!(b, "9d5ed678fe57bcca610140957afab571");
        assert_eq!(
            combined_hash(&[("b.bin", b.as_str()), ("a.bin", a.as_str())]),
            "8d5724c25ee36a2dec9f5d746537c187"
        );
    }

    #[test]
    fn empty_zip_hashes_to_md5_of_empty_string() {
        let mut buf = Cursor::new(Vec::new());
        zip::ZipWriter::new(&mut buf).finish().unwrap();
        assert_eq!(
            zip_content_hash(&buf.into_inner()).as_deref(),
            Some(EMPTY_MD5)
        );
    }

    #[test]
    fn bytes_ending_in_an_archive_are_plain_bytes() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("x", zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"x").unwrap();
            w.finish().unwrap();
        }
        let mut prefixed = b"STATE HEADER".to_vec();
        prefixed.extend_from_slice(&buf.into_inner());
        assert_eq!(zip_content_hash(&prefixed), None);
        assert_eq!(content_hash(&prefixed), md5_hex(&prefixed));
    }

    /// Vectors produced by RomM's own `hash_save_content`, extracted verbatim
    /// from `backend/handler/filesystem/assets_handler.py` at tags `5.4.1` and
    /// `master` (5.5) and run on these exact bytes. Both versions agree on all
    /// of them. The Python-made fixtures cover directory entries, stored and
    /// deflated entries, real timestamps and out-of-order names.
    #[test]
    fn matches_romm_server_vectors() {
        let stored = include_bytes!("../testdata/py_stored_dirs.zip");
        assert_eq!(content_hash(stored), "b2a84add12bf3753a9f957dcbd3167eb");
        let deflated = include_bytes!("../testdata/py_deflated.zip");
        assert_eq!(content_hash(deflated), "0d01eee87acec84ab72be23db4019585");
        // RomM 5.5 hashes bytes that only end in an archive as plain bytes
        // (5.4.1 would hash the archive: 0d01eee87acec84ab72be23db4019585).
        let mut prefixed = b"STATEHDR".to_vec();
        prefixed.extend_from_slice(deflated);
        assert_eq!(content_hash(&prefixed), "cacf1a93a2b75c5ae0de2a4b38a9c03b");

        // Zips built by RommDeck's deterministic writer.
        use crate::unit::build_zip;
        let multi = build_zip(&[
            ("Game.srm".into(), vec![1u8; 8192]),
            ("Game.rtc".into(), b"clock".to_vec()),
        ])
        .unwrap();
        assert_eq!(content_hash(&multi), "b9e43421470e08828ea01ebac144a41e");
        let folder = build_zip(&[
            ("SAVEDATA/DATA.BIN".into(), b"data".to_vec()),
            ("SAVEDATA/ICON0.PNG".into(), b"png".to_vec()),
            ("Pok\u{e9}mon/\u{e4}.sav".into(), b"u".to_vec()),
            ("Z.bin".into(), vec![]),
        ])
        .unwrap();
        assert_eq!(content_hash(&folder), "32766316e7c5842ac38db822ab6467b3");
        let one = build_zip(&[("only.srm".into(), b"x".to_vec())]).unwrap();
        assert_eq!(content_hash(&one), "c85bf0af5b3a56ad800830ce64c05cc7");
        assert_eq!(content_hash(&build_zip(&[]).unwrap()), EMPTY_MD5);
        assert_eq!(
            content_hash(&[0xAAu8; 32768]),
            "c28418534a020122aca59fd3ff9581b5"
        );
    }

    #[test]
    fn hash_cache_hits_until_the_file_changes() {
        let conn = rd_db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Game.srm");
        std::fs::write(&path, b"one").unwrap();
        let cache = HashCache::new(&conn);
        assert_eq!(cache.md5(&path).unwrap(), md5_hex(b"one"));
        let stamp = FileStamp::of(&path).unwrap();
        assert_eq!(
            cache.lookup(&path, stamp).unwrap().as_deref(),
            Some(md5_hex(b"one").as_str())
        );
        // A different size invalidates the entry.
        std::fs::write(&path, b"three").unwrap();
        assert_eq!(cache.md5(&path).unwrap(), md5_hex(b"three"));
        // A stale key never matches.
        assert_eq!(cache.lookup(&path, stamp).unwrap(), None);
    }
}
