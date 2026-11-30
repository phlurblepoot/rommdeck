//! Pure decisions: which files to fetch, where they go, how to answer a
//! download response, and the `.m3u` playlist (design 02 §2.5–2.6).

use std::path::{Path, PathBuf};

use rd_library::install::{safe_component, safe_rel_path};
use rd_library::natural_cmp;
use rd_library::query::GameFileRow;
use rd_model::FileCategory;
use rd_romm::DownloadKind;

/// The category of a mirror file: `None` (RomM sent none) is
/// `Some(FileCategory::None)`; a category this build does not know is `None`.
pub fn category(file: &GameFileRow) -> Option<FileCategory> {
    match file.category.as_deref() {
        None | Some("") => Some(FileCategory::None),
        Some(c) => serde_json::from_value(serde_json::Value::String(c.to_owned())).ok(),
    }
}

/// The files a download takes. With no categories asked for, the default:
/// files whose category is `game` or none. Asking for `Game` also takes
/// uncategorised files (RomM leaves single-file games uncategorised).
pub fn select_files<'a>(
    files: &'a [GameFileRow],
    include: &[FileCategory],
) -> Vec<&'a GameFileRow> {
    files
        .iter()
        .filter(|f| {
            if include.is_empty() {
                return f.is_game_content;
            }
            match category(f) {
                Some(FileCategory::None) => {
                    include.contains(&FileCategory::None) || include.contains(&FileCategory::Game)
                }
                Some(c) => include.contains(&c),
                None => false,
            }
        })
        .collect()
}

/// Where a game's files go, relative to the library root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The game's file (single-file games) or folder (multi-file games).
    pub install_rel: PathBuf,
    /// The game's own folder, for multi-file games.
    pub game_dir: Option<PathBuf>,
    /// Per selected file, its path relative to the root.
    pub files: Vec<PathBuf>,
}

/// Lay a game out under its platform folder (design 02 §2.5):
/// `<fs_slug>/<file>` for a single-file game, and
/// `<fs_slug>/<fs_name_no_ext>/<server relative path>` for a multi-file game
/// (or when several files are taken). Every part is made safe for the local
/// file system and cannot leave the root.
pub fn layout(
    fs_slug: &str,
    fs_name_no_ext: &str,
    has_multiple_files: bool,
    files: &[&GameFileRow],
) -> Layout {
    let platform = PathBuf::from(safe_component(if fs_slug.trim().is_empty() {
        "unknown"
    } else {
        fs_slug.trim()
    }));
    if !has_multiple_files && files.len() == 1 {
        let rel = platform.join(safe_component(&files[0].file_name));
        return Layout {
            install_rel: rel.clone(),
            game_dir: None,
            files: vec![rel],
        };
    }
    let game_dir = platform.join(safe_component(fs_name_no_ext));
    let files = files
        .iter()
        .map(|f| {
            let rel = safe_rel_path(&f.rel_path);
            if rel.as_os_str().is_empty() {
                game_dir.join(safe_component(&f.file_name))
            } else {
                game_dir.join(rel)
            }
        })
        .collect();
    Layout {
        install_rel: game_dir.clone(),
        game_dir: Some(game_dir),
        files,
    }
}

/// What to do with a download response, given the bytes already on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
    /// 206: append to the part file.
    Append,
    /// 200: the whole file follows (a range was ignored, or the file changed
    /// on the server and `If-Range` failed); start the part file over.
    Restart,
    /// 416 and the server's size equals the local size: the part is complete.
    Complete,
    /// 416 otherwise: the part does not match the server; discard it and
    /// ask for the whole file.
    Discard,
}

pub fn on_response(kind: DownloadKind, total_length: Option<u64>, local_len: u64) -> Resume {
    match kind {
        DownloadKind::Partial => Resume::Append,
        DownloadKind::Full => Resume::Restart,
        DownloadKind::RangeNotSatisfiable if total_length == Some(local_len) => Resume::Complete,
        DownloadKind::RangeNotSatisfiable => Resume::Discard,
    }
}

/// Descriptor files that list a disc's data files.
const DESCRIPTORS: &[&str] = &["cue", "gdi", "ccd", "mds", "toc"];
/// Single-file disc images.
const DISC_IMAGES: &[&str] = &[
    "chd", "iso", "pbp", "cso", "zso", "img", "bin", "rvz", "gcz", "wbfs", "cdi", "nrg", "ecm",
];

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The entries of a multi-disc playlist for the given content files (paths
/// relative to the playlist's folder): the descriptors (`.cue`, `.gdi`, …)
/// when there are any, else the disc images, in natural order (`Disc 2`
/// before `Disc 10`). `None` unless there are at least two discs.
pub fn m3u_entries(files: &[PathBuf]) -> Option<Vec<String>> {
    let pick = |exts: &[&str]| -> Vec<String> {
        files
            .iter()
            .filter(|p| exts.contains(&extension(p).as_str()))
            .map(|p| rd_library::install::to_db_path(p))
            .collect()
    };
    let mut entries = pick(DESCRIPTORS);
    if entries.is_empty() {
        entries = pick(DISC_IMAGES);
    }
    if entries.len() < 2 {
        return None;
    }
    entries.sort_by(|a, b| natural_cmp(a, b));
    Some(entries)
}

/// The text of an `.m3u` playlist.
pub fn m3u_text(entries: &[String]) -> String {
    let mut out = entries.join("\n");
    out.push('\n');
    out
}

/// True for a zip archive (by extension).
pub fn is_zip(path: &Path) -> bool {
    extension(path) == "zip"
}

/// Free space a download needs: its size plus 10%.
pub fn space_needed(bytes: u64) -> u64 {
    bytes.saturating_add(bytes / 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(id: i64, rel: &str, category: Option<&str>) -> GameFileRow {
        GameFileRow {
            id,
            file_name: rel.rsplit('/').next().unwrap().to_owned(),
            rel_path: rel.to_owned(),
            size: 10,
            sha1: None,
            md5: None,
            crc: None,
            category: category.map(str::to_owned),
            is_game_content: matches!(category, None | Some("game")),
        }
    }

    #[test]
    fn selects_game_content_by_default_and_extras_on_request() {
        let files = vec![
            f(1, "Game.bin", None),
            f(2, "Game.cue", Some("game")),
            f(3, "dlc/Extra.bin", Some("dlc")),
            f(4, "Manual.pdf", Some("manual")),
            f(5, "Future.dat", Some("hologram")),
        ];
        let ids = |include: &[FileCategory]| -> Vec<i64> {
            select_files(&files, include).iter().map(|f| f.id).collect()
        };
        assert_eq!(ids(&[]), vec![1, 2]);
        assert_eq!(ids(&[FileCategory::Game]), vec![1, 2]);
        assert_eq!(ids(&[FileCategory::Game, FileCategory::Dlc]), vec![1, 2, 3]);
        assert_eq!(ids(&[FileCategory::Manual]), vec![4]);
        assert_eq!(ids(&[FileCategory::None]), vec![1]);
    }

    #[test]
    fn lays_out_single_and_multi_file_games() {
        let single = f(1, "Pocket Farm (USA).gb", None);
        let l = layout("gb", "Pocket Farm (USA)", false, &[&single]);
        assert_eq!(l.install_rel, PathBuf::from("gb/Pocket Farm (USA).gb"));
        assert_eq!(l.files, vec![PathBuf::from("gb/Pocket Farm (USA).gb")]);
        assert_eq!(l.game_dir, None);

        let d1 = f(10, "Disc 1/Twin (Disc 1).cue", Some("game"));
        let d2 = f(11, "Twin (Disc 2).cue", Some("game"));
        let l = layout("psx", "Twin Discs (USA)", true, &[&d1, &d2]);
        assert_eq!(l.install_rel, PathBuf::from("psx/Twin Discs (USA)"));
        assert_eq!(
            l.files,
            vec![
                PathBuf::from("psx/Twin Discs (USA)/Disc 1/Twin (Disc 1).cue"),
                PathBuf::from("psx/Twin Discs (USA)/Twin (Disc 2).cue"),
            ]
        );

        // A single-file game with an extra file taken goes in its own folder.
        let dlc = f(2, "Pocket Farm DLC.gb", Some("dlc"));
        let l = layout("gb", "Pocket Farm (USA)", false, &[&single, &dlc]);
        assert_eq!(l.install_rel, PathBuf::from("gb/Pocket Farm (USA)"));

        // Hostile names stay inside the root.
        let evil = f(3, "../../../etc/passwd", None);
        let l = layout("../psx", "..", true, &[&evil]);
        assert!(
            l.files[0]
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        );
        assert_eq!(l.files[0], PathBuf::from(".._psx/_/etc/passwd"));
    }

    #[test]
    fn resume_decisions() {
        use DownloadKind::*;
        let cases = [
            (Partial, Some(100), 40, Resume::Append),
            (Full, Some(100), 40, Resume::Restart),
            (Full, Some(100), 0, Resume::Restart),
            (RangeNotSatisfiable, Some(100), 100, Resume::Complete),
            (RangeNotSatisfiable, Some(80), 100, Resume::Discard),
            (RangeNotSatisfiable, None, 100, Resume::Discard),
        ];
        for (kind, total, local, want) in cases {
            assert_eq!(
                on_response(kind, total, local),
                want,
                "{kind:?} {total:?} {local}"
            );
        }
    }

    #[test]
    fn playlists_list_discs_in_natural_order() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(
            m3u_entries(&paths(&[
                "Game (Disc 10).cue",
                "Game (Disc 10).bin",
                "Game (Disc 2).cue",
                "Game (Disc 2).bin",
                "Game (Disc 1).CUE",
                "Game (Disc 1).bin",
            ])),
            Some(vec![
                "Game (Disc 1).CUE".to_owned(),
                "Game (Disc 2).cue".into(),
                "Game (Disc 10).cue".into()
            ])
        );
        // Without descriptors, the images themselves.
        assert_eq!(
            m3u_entries(&paths(&["b/Disc 2.chd", "a/Disc 1.chd", "readme.txt"])),
            Some(vec!["a/Disc 1.chd".to_owned(), "b/Disc 2.chd".into()])
        );
        // One disc needs no playlist.
        assert_eq!(m3u_entries(&paths(&["Game.cue", "Game.bin"])), None);
        assert_eq!(m3u_entries(&[]), None);
        assert_eq!(
            m3u_text(&["a.cue".into(), "b.cue".into()]),
            "a.cue\nb.cue\n"
        );
    }

    #[test]
    fn space_and_archives() {
        assert_eq!(space_needed(1000), 1100);
        assert_eq!(space_needed(u64::MAX), u64::MAX);
        assert!(is_zip(Path::new("x/Game.ZIP")));
        assert!(!is_zip(Path::new("Game.7z")));
    }
}
