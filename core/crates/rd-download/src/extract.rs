//! Zip extraction for players that cannot open archives (design 02 §2.6).

use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;

/// Extract `archive` into `dest`, returning the extracted files (paths
/// relative to `dest`) and their sizes, in archive order.
///
/// Entries are written to a staging folder next to `dest` first and moved in
/// only once the whole archive extracted, so a failure leaves `dest` as it
/// was. Files already in `dest` with the same name are replaced; nothing
/// else in `dest` is touched. Entries whose names would leave the folder
/// (`../`, absolute paths) are skipped.
pub fn extract_zip(archive: &Path, dest: &Path) -> anyhow::Result<Vec<(PathBuf, u64)>> {
    let file =
        std::fs::File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(io::BufReader::new(file))
        .with_context(|| format!("reading {}", archive.display()))?;
    let staging = staging_dir(dest);
    if staging.exists() {
        std::fs::remove_dir_all(&staging)?;
    }
    std::fs::create_dir_all(&staging)?;
    let result = (|| -> anyhow::Result<Vec<(PathBuf, u64)>> {
        let mut out = Vec::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let Some(name) = entry.enclosed_name() else {
                tracing::warn!(index = i, "skipping an archive entry with an unsafe name");
                continue;
            };
            let target = staging.join(&name);
            if entry.is_dir() {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut writer = io::BufWriter::new(std::fs::File::create(&target)?);
            let written = io::copy(&mut entry, &mut writer)?;
            io::Write::flush(&mut writer)?;
            anyhow::ensure!(
                written == entry.size(),
                "{} is truncated in the archive",
                name.display()
            );
            out.push((name, written));
        }
        Ok(out)
    })();
    let files = match result {
        Ok(files) => files,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
    };
    for (rel, _) in &files {
        let to = dest.join(rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(staging.join(rel), &to)
            .with_context(|| format!("moving {} into place", rel.display()))?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(files)
}

fn staging_dir(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".extracting");
    dest.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            if name.ends_with('/') {
                w.add_directory(*name, opts).unwrap();
            } else {
                w.start_file(*name, opts).unwrap();
                w.write_all(data).unwrap();
            }
        }
        w.finish().unwrap();
    }

    #[test]
    fn extracts_into_the_folder_and_keeps_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("Game (USA).zip");
        make_zip(
            &archive,
            &[
                ("Game (USA).gba", b"rom data".as_slice()),
                ("extras/", b""),
                ("extras/readme.txt", b"hi"),
            ],
        );
        let dest = dir.path().join("Game (USA)");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("mine.sav"), b"keep").unwrap();
        std::fs::write(dest.join("Game (USA).gba"), b"stale").unwrap();

        let files = extract_zip(&archive, &dest).unwrap();
        assert_eq!(
            files,
            vec![
                (PathBuf::from("Game (USA).gba"), 8),
                (PathBuf::from("extras/readme.txt"), 2)
            ]
        );
        assert_eq!(
            std::fs::read(dest.join("Game (USA).gba")).unwrap(),
            b"rom data"
        );
        assert_eq!(
            std::fs::read(dest.join("extras/readme.txt")).unwrap(),
            b"hi"
        );
        assert_eq!(std::fs::read(dest.join("mine.sav")).unwrap(), b"keep");
        assert!(!dir.path().join("Game (USA).extracting").exists());
    }

    #[test]
    fn skips_entries_that_would_escape() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("evil.zip");
        make_zip(
            &archive,
            &[("../outside.txt", b"no".as_slice()), ("ok.bin", b"yes")],
        );
        let dest = dir.path().join("out");
        let files = extract_zip(&archive, &dest).unwrap();
        assert_eq!(files, vec![(PathBuf::from("ok.bin"), 3)]);
        assert!(!dir.path().join("outside.txt").exists());
    }

    #[test]
    fn a_broken_archive_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("broken.zip");
        std::fs::write(&archive, b"PK\x03\x04 not really a zip").unwrap();
        let dest = dir.path().join("out");
        assert!(extract_zip(&archive, &dest).is_err());
        assert!(!dest.exists());
        assert!(!dir.path().join("out.extracting").exists());
    }
}
