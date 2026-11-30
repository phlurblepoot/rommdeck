//! Install records: launch paths, uninstall and the disk check.

use std::path::{Path, PathBuf};

use rd_model::{GameId, InstallState};
use rusqlite::{Connection, params};
use serde_json::json;

use super::{SERVER, db, rom};
use crate::install::{self, InstalledFile};
use crate::{mirror, roots};

const TWIN_55: &str =
    include_str!("../../../rd-romm/tests/fixtures/5.5.0-beta.1/rom_detail_multi_file.json");

fn file(id: i64, rel: &str, size: u64) -> InstalledFile {
    InstalledFile {
        file_id: id,
        rel_path: rel.into(),
        size,
        sha1: None,
        verified: true,
    }
}

fn write(root: &Path, f: &InstalledFile) {
    let p = root.join(&f.rel_path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, vec![7u8; f.size as usize]).unwrap();
}

fn put_install(conn: &Connection, root: i64, rel: &str, files: &[InstalledFile]) {
    conn.execute(
        "INSERT OR REPLACE INTO install (server_id, game_id, root_id, rel_path, state, files, size_bytes, installed_at)
         VALUES (1, 10, ?1, ?2, 'installed', ?3, 100, '2026-11-30T00:00:00.000000Z')",
        params![root, rel, serde_json::to_string(files).unwrap()],
    )
    .unwrap();
}

/// Twin Discs installed under a temporary root, with a DLC file and an m3u.
fn twin_installed(conn: &Connection, root: &Path) -> Vec<InstalledFile> {
    let mut twin = rom(serde_json::from_str(TWIN_55).unwrap());
    // Make one file a DLC, which launching leaves out.
    twin.files.push(
        serde_json::from_value(json!({
            "id": 14, "rom_id": 10, "file_name": "Bonus.bin",
            "full_path": "roms/psx/Twin Discs (USA)/dlc/Bonus.bin", "category": "dlc"
        }))
        .unwrap(),
    );
    mirror::upsert_game(conn, SERVER, &twin, true).unwrap();
    let root_id = roots::add(conn, &root.to_string_lossy()).unwrap();
    let dir = "psx/Twin Discs (USA)";
    let files = vec![
        file(10, &format!("{dir}/Twin Discs (USA) (Disc 1).bin"), 40),
        file(11, &format!("{dir}/Twin Discs (USA) (Disc 1).cue"), 8),
        file(12, &format!("{dir}/Twin Discs (USA) (Disc 2).bin"), 40),
        file(13, &format!("{dir}/Twin Discs (USA) (Disc 2).cue"), 8),
        file(14, &format!("{dir}/dlc/Bonus.bin"), 4),
        file(
            install::GENERATED_FILE_ID,
            &format!("{dir}/Twin Discs (USA).m3u"),
            60,
        ),
    ];
    for f in &files {
        write(root, f);
    }
    put_install(conn, root_id.0, dir, &files);
    files
}

#[test]
fn content_and_launch_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let db = db();
    let conn = db.lock().unwrap();
    twin_installed(&conn, tmp.path());
    let dir = tmp.path().join("psx/Twin Discs (USA)");
    let content = install::content_paths(&conn, SERVER, GameId(10)).unwrap();
    assert_eq!(
        content,
        vec![
            dir.join("Twin Discs (USA) (Disc 1).bin"),
            dir.join("Twin Discs (USA) (Disc 1).cue"),
            dir.join("Twin Discs (USA) (Disc 2).bin"),
            dir.join("Twin Discs (USA) (Disc 2).cue"),
        ],
        "no DLC, no generated playlist"
    );
    assert_eq!(
        install::launch_path(&conn, SERVER, GameId(10)).unwrap(),
        Some(dir.join("Twin Discs (USA).m3u"))
    );

    // Without the playlist the first descriptor is launched.
    let row = install::get(&conn, SERVER, GameId(10)).unwrap().unwrap();
    let without: Vec<InstalledFile> = row
        .files
        .into_iter()
        .filter(|f| f.file_id != install::GENERATED_FILE_ID)
        .collect();
    put_install(
        &conn,
        row.root_id.unwrap(),
        row.rel_path.as_deref().unwrap(),
        &without,
    );
    assert_eq!(
        install::launch_path(&conn, SERVER, GameId(10)).unwrap(),
        Some(dir.join("Twin Discs (USA) (Disc 1).cue"))
    );
    assert_eq!(
        install::launch_path(&conn, SERVER, GameId(99)).unwrap(),
        None
    );
    assert!(
        install::content_paths(&conn, SERVER, GameId(99))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn uninstall_deletes_only_the_install_and_tidies_empty_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let db = db();
    let conn = db.lock().unwrap();
    let files = twin_installed(&conn, tmp.path());
    // Something of the user's next to the game, and a partial download.
    let mine = tmp.path().join("psx/notes.txt");
    std::fs::write(&mine, "keep me").unwrap();
    let target = tmp.path().join("psx/Twin Discs (USA)/extra.bin");
    std::fs::write(format!("{}.part", target.display()), "partial").unwrap();
    conn.execute(
        "INSERT INTO download (server_id, game_id, file_id, file_name, target_path, size, state, created_at, updated_at)
         VALUES (1, 10, 99, 'extra.bin', ?1, 10, 'paused', 'now', 'now')",
        params![target.to_string_lossy()],
    )
    .unwrap();

    // Forgetting without deleting keeps the files.
    install::uninstall(&conn, SERVER, GameId(10), false).unwrap();
    assert!(install::get(&conn, SERVER, GameId(10)).unwrap().is_none());
    assert!(tmp.path().join(&files[0].rel_path).exists());

    put_install(&conn, 1, "psx/Twin Discs (USA)", &files);
    conn.execute(
        "INSERT INTO download (server_id, game_id, file_id, file_name, target_path, size, state, created_at, updated_at)
         VALUES (1, 10, 99, 'extra.bin', ?1, 10, 'paused', 'now', 'now')",
        params![target.to_string_lossy()],
    )
    .unwrap();
    install::uninstall(&conn, SERVER, GameId(10), true).unwrap();
    assert!(
        !tmp.path().join("psx/Twin Discs (USA)").exists(),
        "empty game folder removed"
    );
    assert!(mine.exists(), "the user's file stays");
    assert!(tmp.path().join("psx").is_dir());
    assert!(tmp.path().is_dir(), "the root itself stays");
    let downloads: i64 = conn
        .query_row("SELECT COUNT(*) FROM download", [], |r| r.get(0))
        .unwrap();
    assert_eq!(downloads, 0);
}

#[test]
fn verify_on_disk_marks_missing_and_recovers() {
    let tmp = tempfile::tempdir().unwrap();
    let db = db();
    let conn = db.lock().unwrap();
    let files = twin_installed(&conn, tmp.path());
    assert_eq!(install::verify_on_disk(&conn, SERVER).unwrap(), 0);

    let gone: PathBuf = tmp.path().join(&files[2].rel_path);
    std::fs::remove_file(&gone).unwrap();
    assert_eq!(install::verify_on_disk(&conn, SERVER).unwrap(), 1);
    let state = |conn: &Connection| {
        install::get(conn, SERVER, GameId(10))
            .unwrap()
            .unwrap()
            .state
    };
    assert_eq!(state(&conn), InstallState::Missing);
    assert_eq!(
        install::verify_on_disk(&conn, SERVER).unwrap(),
        0,
        "already missing"
    );

    // A truncated file counts as missing too; a restored one recovers.
    write(tmp.path(), &files[2]);
    assert_eq!(install::verify_on_disk(&conn, SERVER).unwrap(), 0);
    assert_eq!(state(&conn), InstallState::Installed);
    std::fs::write(&gone, b"short").unwrap();
    assert_eq!(install::verify_on_disk(&conn, SERVER).unwrap(), 1);

    // A removed game comes back as orphaned, not installed.
    write(tmp.path(), &files[2]);
    mirror::mark_games_removed(&conn, SERVER, &[10]).unwrap();
    install::verify_on_disk(&conn, SERVER).unwrap();
    assert_eq!(state(&conn), InstallState::Orphaned);
}

#[test]
fn server_paths_cannot_escape_the_library() {
    let cases = [
        ("Disc 1/game.cue", "Disc 1/game.cue"),
        ("../../etc/passwd", "etc/passwd"),
        ("/abs/path.bin", "abs/path.bin"),
        ("a\\..\\b.bin", "a/b.bin"),
        ("./x/./y", "x/y"),
    ];
    for (raw, want) in cases {
        assert_eq!(
            install::to_db_path(&install::safe_rel_path(raw)),
            want,
            "{raw}"
        );
    }
    assert_eq!(install::safe_component(".."), "_");
    assert_eq!(install::safe_component(""), "_");
    if cfg!(windows) {
        assert_eq!(install::safe_component("What? Game: 2."), "What_ Game_ 2");
    } else {
        assert_eq!(install::safe_component("What? Game: 2"), "What? Game: 2");
    }
}
