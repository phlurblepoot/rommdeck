//! Checking a downloaded file against the server's hashes.

use std::io::Read;
use std::path::Path;

use md5::Md5;
use sha1::{Digest, Sha1};

/// The hashes the server knows for a file (any may be missing).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expected {
    pub size: u64,
    pub sha1: Option<String>,
    pub md5: Option<String>,
    pub crc: Option<String>,
}

/// How a file compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Size and the strongest known hash match. `hashed` is false when the
    /// server had no hash at all (only the size was checked).
    Ok { hashed: bool },
    /// The size differs.
    WrongSize { found: u64 },
    /// The hash differs (`kind` is `sha1`, `md5` or `crc32`).
    WrongHash { kind: &'static str },
}

/// Check the size, then the SHA-1 (or MD5, or CRC32 when SHA-1 is missing).
pub fn check(path: &Path, expected: &Expected) -> std::io::Result<Verdict> {
    let size = std::fs::metadata(path)?.len();
    if size != expected.size {
        return Ok(Verdict::WrongSize { found: size });
    }
    let want = |v: &Option<String>| {
        v.as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
    };
    let (kind, want) = if let Some(h) = want(&expected.sha1) {
        ("sha1", h)
    } else if let Some(h) = want(&expected.md5) {
        ("md5", h)
    } else if let Some(h) = want(&expected.crc) {
        ("crc32", h)
    } else {
        return Ok(Verdict::Ok { hashed: false });
    };
    let matches = |got: &str| {
        if kind == "crc32" {
            // RomM may drop leading zeros of a CRC.
            got.trim_start_matches('0') == want.trim_start_matches('0')
        } else {
            got == want
        }
    };
    if matches(&hash_file(path, kind)?) {
        return Ok(Verdict::Ok { hashed: true });
    }
    // RomM hashes the *contents* of compressed files, not the archive itself
    // (`roms_handler._calculate_rom_hashes`): for a zip, the largest member's
    // decompressed bytes. Compare the same way before declaring a mismatch.
    match zip_largest_member_hash(path, kind) {
        ZipHash::Hash(h) if matches(&h) => return Ok(Verdict::Ok { hashed: true }),
        ZipHash::Hash(_) => return Ok(Verdict::WrongHash { kind }),
        // A zip using a compression method we cannot decode: size only.
        ZipHash::Unsupported => return Ok(Verdict::Ok { hashed: false }),
        ZipHash::NotZip => {}
    }
    // Other archives RomM hashes by content (7z, tar, gz, bz2, rar) cannot be
    // decompressed here yet: accept them on size alone.
    if is_other_archive(path) {
        return Ok(Verdict::Ok { hashed: false });
    }
    Ok(Verdict::WrongHash { kind })
}

/// The content hash RomM records for a zip file.
#[derive(Debug, PartialEq, Eq)]
enum ZipHash {
    /// Hash of the largest member's decompressed bytes.
    Hash(String),
    /// A zip whose largest member uses a compression method we cannot decode.
    Unsupported,
    /// Not a readable zip, or a zip with no files.
    NotZip,
}

/// Hash the largest non-directory member of a zip, as RomM does: by
/// uncompressed size, the first such member in central-directory order on a
/// tie (Python's `max`).
fn zip_largest_member_hash(path: &Path, kind: &str) -> ZipHash {
    let Ok(file) = std::fs::File::open(path) else {
        return ZipHash::NotZip;
    };
    let Ok(mut archive) = zip::ZipArchive::new(std::io::BufReader::new(file)) else {
        return ZipHash::NotZip;
    };
    let mut largest: Option<(usize, u64)> = None;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index_raw(i) else {
            return ZipHash::NotZip;
        };
        if entry.is_dir() {
            continue;
        }
        if largest.is_none_or(|(_, size)| entry.size() > size) {
            largest = Some((i, entry.size()));
        }
    }
    let Some((index, _)) = largest else {
        return ZipHash::NotZip;
    };
    let mut entry = match archive.by_index(index) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::UnsupportedArchive(_)) => return ZipHash::Unsupported,
        Err(_) => return ZipHash::NotZip,
    };
    match hash_reader(&mut entry, kind) {
        Ok(h) => ZipHash::Hash(h),
        // A member that fails to decompress is corrupt: report its (wrong) hash.
        Err(_) => ZipHash::Hash(String::new()),
    }
}

/// Archive types RomM hashes by content that this build cannot decompress.
fn is_other_archive(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    [
        ".7z", ".tar", ".tar.gz", ".tgz", ".gz", ".tar.bz2", ".tbz2", ".bz2", ".tar.xz", ".txz",
        ".rar",
    ]
    .iter()
    .any(|ext| name.ends_with(ext))
}

/// Hex digest of a file (`sha1`, `md5` or `crc32`).
pub fn hash_file(path: &Path, kind: &str) -> std::io::Result<String> {
    hash_reader(&mut std::fs::File::open(path)?, kind)
}

/// Hex digest of everything a reader yields (`sha1`, `md5` or `crc32`).
fn hash_reader(file: &mut impl Read, kind: &str) -> std::io::Result<String> {
    let mut buf = vec![0u8; 1 << 20];
    let mut sha1 = Sha1::new();
    let mut md5 = Md5::new();
    let mut crc = crc32fast::Hasher::new();
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        match kind {
            "sha1" => sha1.update(&buf[..n]),
            "md5" => md5.update(&buf[..n]),
            _ => crc.update(&buf[..n]),
        }
    }
    Ok(match kind {
        "sha1" => hex::encode(sha1.finalize()),
        "md5" => hex::encode(md5.finalize()),
        _ => format!("{:08x}", crc.finalize()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_zip(path: &Path, members: &[(&str, &[u8])]) {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, data) in members {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    fn sha1_hex(data: &[u8]) -> String {
        hex::encode(Sha1::digest(data))
    }

    #[test]
    fn zips_verify_against_their_largest_member_like_romm() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Game (USA).zip");
        let rom = vec![7u8; 4096];
        write_zip(&p, &[("readme.txt", b"hello"), ("Game (USA).gba", &rom)]);
        let size = std::fs::metadata(&p).unwrap().len();
        let expected = |sha1: String| Expected {
            size,
            sha1: Some(sha1),
            md5: None,
            crc: None,
        };
        // RomM's recorded hash is the largest member's, not the archive's.
        assert_eq!(
            check(&p, &expected(sha1_hex(&rom))).unwrap(),
            Verdict::Ok { hashed: true }
        );
        // The archive's own hash still matches too.
        let whole = hash_file(&p, "sha1").unwrap();
        assert_eq!(
            check(&p, &expected(whole)).unwrap(),
            Verdict::Ok { hashed: true }
        );
        // Anything else is a real mismatch.
        assert_eq!(
            check(&p, &expected(sha1_hex(b"hello"))).unwrap(),
            Verdict::WrongHash { kind: "sha1" }
        );
    }

    /// `testdata/romm_vector.zip` (a small readme, a directory entry and a
    /// 70,000-byte member) hashed by RomM itself: `utils.archives.read_zip_file`
    /// run inside the 5.4.1 and 5.5.0-beta.1 server containers. Both agree.
    #[test]
    fn matches_romm_server_zip_hashes() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/romm_vector.zip");
        let size = std::fs::metadata(&p).unwrap().len();
        let only = |sha1: Option<&str>, md5: Option<&str>, crc: Option<&str>| Expected {
            size,
            sha1: sha1.map(str::to_owned),
            md5: md5.map(str::to_owned),
            crc: crc.map(str::to_owned),
        };
        for e in [
            only(Some("863b24f62f373af00b95d8bdc22b0c5f91b3c70c"), None, None),
            only(None, Some("85a28aefe62fc7a11f4e1773d56bcef0"), None),
            only(None, None, Some("e0290e8e")),
        ] {
            assert_eq!(
                check(&p, &e).unwrap(),
                Verdict::Ok { hashed: true },
                "{e:?}"
            );
        }
        // The archive's own SHA-1 differs: comparing only that was the bug.
        assert_eq!(
            hash_file(&p, "sha1").unwrap(),
            "acd884d921798bde23a739cb1a373b3360a7c33f"
        );
    }

    #[test]
    fn zip_size_ties_pick_the_first_member() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("tie.zip");
        write_zip(&p, &[("a.bin", b"aaaa"), ("b.bin", b"bbbb")]);
        assert_eq!(
            zip_largest_member_hash(&p, "sha1"),
            ZipHash::Hash(sha1_hex(b"aaaa"))
        );
    }

    #[test]
    fn other_archives_are_accepted_on_size_when_the_raw_hash_differs() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["g.7z", "g.tar.gz", "g.rar"] {
            let p = dir.path().join(name);
            std::fs::write(&p, b"not really an archive").unwrap();
            let e = Expected {
                size: 21,
                sha1: Some("00".repeat(20)),
                md5: None,
                crc: None,
            };
            assert_eq!(
                check(&p, &e).unwrap(),
                Verdict::Ok { hashed: false },
                "{name}"
            );
        }
        // A plain ROM with the wrong hash is still a mismatch.
        let p = dir.path().join("g.sfc");
        std::fs::write(&p, b"not really an archive").unwrap();
        let e = Expected {
            size: 21,
            sha1: Some("00".repeat(20)),
            md5: None,
            crc: None,
        };
        assert_eq!(check(&p, &e).unwrap(), Verdict::WrongHash { kind: "sha1" });
    }

    #[test]
    fn checks_size_then_the_strongest_hash() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f.bin");
        std::fs::write(&p, b"hello world").unwrap();
        let sha1 = "2aae6c35c94fcfb415dbe95f408b9ce91ee846ed".to_owned();
        let md5 = "5eb63bbbe01eeed093cb22bb8f5acdc3".to_owned();
        let crc = "0d4a1185".to_owned();
        let e = |sha1: Option<&str>, md5: Option<&str>, crc: Option<&str>| Expected {
            size: 11,
            sha1: sha1.map(str::to_owned),
            md5: md5.map(str::to_owned),
            crc: crc.map(str::to_owned),
        };
        let cases = [
            (e(Some(&sha1), None, None), Verdict::Ok { hashed: true }),
            (
                e(Some(&sha1.to_uppercase()), None, None),
                Verdict::Ok { hashed: true },
            ),
            (
                e(Some("00"), Some(&md5), None),
                Verdict::WrongHash { kind: "sha1" },
            ),
            (
                e(None, Some(&md5), Some("bad")),
                Verdict::Ok { hashed: true },
            ),
            (
                e(None, Some("00"), None),
                Verdict::WrongHash { kind: "md5" },
            ),
            (e(None, None, Some(&crc)), Verdict::Ok { hashed: true }),
            (e(None, None, Some("d4a1185")), Verdict::Ok { hashed: true }),
            (
                e(Some(""), None, Some("12345678")),
                Verdict::WrongHash { kind: "crc32" },
            ),
            (e(None, None, None), Verdict::Ok { hashed: false }),
        ];
        for (expected, want) in cases {
            assert_eq!(check(&p, &expected).unwrap(), want, "{expected:?}");
        }
        let wrong_size = Expected {
            size: 12,
            ..Expected::default()
        };
        assert_eq!(
            check(&p, &wrong_size).unwrap(),
            Verdict::WrongSize { found: 11 }
        );
    }
}
