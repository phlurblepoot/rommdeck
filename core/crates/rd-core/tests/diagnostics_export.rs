//! Export diagnostics end to end (no testbed needed): the real log file
//! fills up while a core plays a game offline, then the export zips it with
//! the summary, and nothing secret is left in either.
//!
//! The only test in this binary: it installs the process-wide log and
//! points `HOME` at a synthetic home folder.

#![cfg(target_os = "linux")]

mod common;

use std::io::Read;

use common::*;
use rd_core::PlayResult;

#[test]
fn a_played_session_is_in_the_exported_log_with_secrets_hidden() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home/someone");
    std::fs::create_dir_all(&home).unwrap();
    // SAFETY: the only test of this binary, before any thread of its own.
    unsafe { std::env::set_var("HOME", &home) };

    let mut d = Device::new(&home, "dev", "diagnostics device", "rdtdiag");
    let logs = d.dir.join("data/logs");
    assert!(
        rd_core::logging::init(&logs).unwrap(),
        "first init installs"
    );
    assert!(
        !rd_core::logging::init(&logs).unwrap(),
        "later ones do nothing"
    );

    // Paired with a server that cannot be reached, whose address is an IP.
    d.seed_paired(OFFLINE_URL, "5.4.1");
    d.start();
    let rom = fake_rom();
    d.seed_install(&rom);
    assert!(matches!(d.play(rom.id, "X1"), PlayResult::Launched { .. }));
    tracing::warn!(
        target: "rd_core::pairing",
        "test: {OFFLINE_URL}/api/heartbeat refused Bearer rmm_seeded_token_abcdef"
    );

    let out = tmp.path().join("out");
    let zip_path = d.wait(d.core().export_diagnostics(out.clone())).unwrap();
    assert_eq!(zip_path.parent(), Some(out.as_path()));
    let name = zip_path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with("RommDeck-diagnostics-") && name.ends_with("Z.zip"),
        "{name}"
    );

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
    let mut read = |entry: &str| {
        let mut text = String::new();
        zip.by_name(entry)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    };
    let summary = read("summary.txt");
    let log = read("logs/rommdeck.log");

    for expected in [
        "Mode: RomM",
        "Data folder: ~/dev/data",
        "Log levels: warn,rd_=info",
        "Paired: yes",
        "Address: http://<server>:9 (this device)",
        "Version: 5.4.1",
        "Online: no",
        "Device id: dev-seeded",
        "~/dev/library (",
        "RommDeck test emulator [custom.rdtest], set by hand",
        "Location: ~/dev/emu/rd-dummy-emu",
        "Config: ~/dev/emu/retroarch.cfg (read)",
        "Saves: ~/dev/saves (from the config)",
        "Installs: installed 1",
        "Play sessions: 1",
    ] {
        assert!(
            summary.contains(expected),
            "missing {expected:?} in\n{summary}"
        );
    }
    for expected in [
        "INFO rd_core::logging: RommDeck ",
        "INFO rd_core::adapters::locator: session end: ",
        "~/dev/saves",
        "WARN rd_core::pairing: test: http://<server>:9/api/heartbeat refused Bearer <redacted>",
    ] {
        assert!(log.contains(expected), "missing {expected:?} in\n{log}");
    }
    let home_text = home.to_string_lossy();
    for (name, text) in [("summary", &summary), ("log", &log)] {
        for hidden in [home_text.as_ref(), "127.0.0.1", "rmm_seeded"] {
            assert!(!text.contains(hidden), "{hidden:?} in the {name}:\n{text}");
        }
    }
    d.stop();
}
