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
    let got = hash_file(path, kind)?;
    let matches = if kind == "crc32" {
        // RomM may drop leading zeros of a CRC.
        got.trim_start_matches('0') == want.trim_start_matches('0')
    } else {
        got == want
    };
    Ok(if matches {
        Verdict::Ok { hashed: true }
    } else {
        Verdict::WrongHash { kind }
    })
}

/// Hex digest of a file (`sha1`, `md5` or `crc32`).
pub fn hash_file(path: &Path, kind: &str) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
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
