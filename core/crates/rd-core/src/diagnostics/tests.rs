use std::io::Read;

use chrono::TimeZone;

use super::*;
use crate::logging::{self, KEEP_ROTATED, MAX_FILE_BYTES, RotatingFile};

/// The servers and home folder of a synthetic Windows install.
fn windows_redactions() -> Redactions {
    Redactions::new(
        [
            "https://romm.home.lan:8443/",
            "http://192.168.1.20:8080",
            "http://[fd00::20]:8080",
        ],
        Some(Path::new(r"C:\Users\someone")),
    )
}

#[test]
fn redaction_hides_tokens_addresses_and_the_home_folder() {
    let r = windows_redactions();
    // (input, written)
    let table = [
        // Tokens.
        ("token=rmm_0123456789abcdef", "token=<redacted>"),
        ("pasted rmm_0123456789abcdef!", "pasted <redacted>!"),
        (
            "Authorization: Bearer eyJhbGc.iOi-J9",
            "Authorization: Bearer <redacted>",
        ),
        (
            r#"{"access_token":"abcDEF123","token_type":"bearer"}"#,
            r#"{"access_token":"<redacted>","token_type":"bearer"}"#,
        ),
        (
            r#"device_code: Some("XYZ-123"), interval=5"#,
            r#"device_code: Some("<redacted>"), interval=5"#,
        ),
        ("x-auth-token: s3cr3t next", "x-auth-token: <redacted> next"),
        ("password = 'hunter2'", "password = '<redacted>'"),
        // Not secrets.
        ("token_ref=romm-token/1", "token_ref=romm-token/1"),
        (
            "the RomM token is missing from the keystore",
            "the RomM token is missing from the keystore",
        ),
        ("ApiToken(***) for rmm_ only", "ApiToken(***) for rmm_ only"),
        ("rd_romm::token::refresh ok", "rd_romm::token::refresh ok"),
        // Web addresses: the host goes, scheme, port and path stay.
        (
            "error sending request for url (https://romm.home.lan:8443/api/heartbeat)",
            "error sending request for url (https://<server>:8443/api/heartbeat)",
        ),
        (
            "GET http://admin:pw@192.168.1.20:8080/api/roms?id=3",
            "GET http://<server>:8080/api/roms?id=3",
        ),
        ("see https://other.example.org/x", "see https://<server>/x"),
        ("HTTP://[fe80::1]:8080/", "HTTP://<server>:8080/"),
        ("url=\"https://romm.home.lan\"", "url=\"https://<server>\""),
        ("file:///C:/Temp/a.txt", "file:///C:/Temp/a.txt"),
        // A paired server's host anywhere else.
        (
            "dns error: failed to lookup address for romm.home.lan",
            "dns error: failed to lookup address for <server>",
        ),
        (
            "could not reach ROMM.Home.LAN.",
            "could not reach <server>.",
        ),
        ("peer 192.168.1.20:8080 reset", "peer <server>:8080 reset"),
        ("peer fd00::20 reset", "peer <server> reset"),
        // Only whole names.
        ("romm.home.lan.example.com", "romm.home.lan.example.com"),
        ("myromm.home.lan", "myromm.home.lan"),
        ("192.168.1.200", "192.168.1.200"),
        // The home folder, however it is written.
        (
            r"C:\Users\someone\AppData\Roaming\dev.rommdeck\logs",
            r"~\AppData\Roaming\dev.rommdeck\logs",
        ),
        (
            "C:/Users/someone/Documents/RommDeck",
            "~/Documents/RommDeck",
        ),
        (
            r#"path="C:\\Users\\someone\\RetroArch\\saves""#,
            r#"path="~\\RetroArch\\saves""#,
        ),
        (r"c:\users\SOMEONE\x", r"~\x"),
        (r"\\?\C:\Users\someone\x", r"\\?\~\x"),
        (r"C:\Users\someone", "~"),
        (r"C:\Users\someone2\x", r"C:\Users\someone2\x"),
        (r"C:\Users\someone.old\x", r"C:\Users\someone.old\x"),
        (r"D:\C:\Users\someoneelse", r"D:\C:\Users\someoneelse"),
        // Everything at once, as a real log line.
        (
            r#"2026-11-30T10:15:00Z  WARN rd_core::pairing: https://romm.home.lan:8443 refused Bearer rmm_0123456789abcdef path=C:\Users\someone\RommDeck"#,
            r#"2026-11-30T10:15:00Z  WARN rd_core::pairing: https://<server>:8443 refused Bearer <redacted> path=~\RommDeck"#,
        ),
        // Placeholders and plain text are left alone.
        (
            "https://<server>:8443 <redacted>",
            "https://<server>:8443 <redacted>",
        ),
        (
            "Sky Garden (USA).sfc — 3 saves",
            "Sky Garden (USA).sfc — 3 saves",
        ),
    ];
    for (input, written) in table {
        assert_eq!(r.apply(input), written, "{input}");
    }
}

#[test]
fn a_full_log_is_redacted_in_one_pass() {
    // Four full log files of lines that each hold a secret key and a host.
    let line = "INFO rd_romm: token: abc password=x romm.home.lan secret ok\n";
    let text = line.repeat(8 * 1024 * 1024 / line.len());
    let started = std::time::Instant::now();
    let out = windows_redactions().apply(&text);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
    assert!(
        out.starts_with("INFO rd_romm: token: <redacted> password=<redacted> <server> secret ok\n")
    );
    assert!(!out.contains("abc") && !out.contains("romm.home.lan"));
}

#[test]
fn a_unix_home_folder_is_hidden_only_as_a_whole() {
    let r = Redactions::new(Vec::<String>::new(), Some(Path::new("/home/someone/")));
    let table = [
        (
            "/home/someone/.config/retroarch/retroarch.cfg",
            "~/.config/retroarch/retroarch.cfg",
        ),
        ("cwd=/home/someone", "cwd=~"),
        ("/home/someone2/x", "/home/someone2/x"),
        ("/mnt/home/someone/x", "/mnt/home/someone/x"),
    ];
    for (input, written) in table {
        assert_eq!(r.apply(input), written, "{input}");
    }
}

#[test]
fn home_spellings_skip_roots_and_cover_windows_forms() {
    // (home, spellings)
    let table: [(&str, &[&str]); 5] = [
        ("/", &[]),
        (r"C:\", &[]),
        ("/root", &["/root"]),
        ("/home/someone/", &["/home/someone"]),
        (
            r"C:\Users\someone",
            &[
                r"C:\\Users\\someone",
                r"C:\Users\someone",
                "C:/Users/someone",
            ],
        ),
    ];
    for (home, spellings) in table {
        assert_eq!(home_spellings(Path::new(home)), spellings, "{home}");
    }
}

#[test]
fn server_hosts_and_their_kinds() {
    // (address, host, kind)
    let table = [
        (
            "https://romm.home.lan:8443/",
            Some("romm.home.lan"),
            "a host name",
        ),
        ("http://admin:pw@Host.Lan", Some("host.lan"), "a host name"),
        (
            "http://192.168.1.20:8080",
            Some("192.168.1.20"),
            "an IP address",
        ),
        (
            "http://[fd00::20]:8080/romm",
            Some("fd00::20"),
            "an IP address",
        ),
        ("http://localhost:8541", Some("localhost"), "this device"),
        ("http://127.0.0.1:9", Some("127.0.0.1"), "this device"),
        ("romm.lan", Some("romm.lan"), "a host name"),
        ("", None, "unknown host"),
    ];
    for (url, host, kind) in table {
        assert_eq!(url_host(url).as_deref(), host, "{url}");
        assert_eq!(host_kind(url), kind, "{url}");
    }
}

#[test]
fn android_exports_go_to_downloads_with_all_files_access() {
    let app = "/storage/emulated/0/Android/data/dev.rommdeck.app/files";
    let second_user = "/storage/emulated/10/Android/data/dev.rommdeck.app/files";
    // (all-files access, app files folder, destination)
    let table = [
        (true, Some(app), Some("/storage/emulated/0/Download")),
        (
            true,
            Some(second_user),
            Some("/storage/emulated/10/Download"),
        ),
        (true, None, Some("/storage/emulated/0/Download")),
        (
            true,
            Some("/odd/place"),
            Some("/storage/emulated/0/Download"),
        ),
        (false, Some(app), Some(app)),
        (false, None, None),
    ];
    for (access, files, dest) in table {
        assert_eq!(
            android_export_folder(access, files.map(Path::new)),
            dest.map(PathBuf::from),
            "{access} {files:?}"
        );
    }
}

#[test]
fn sizes_read_naturally() {
    let table = [
        (0, "0 B"),
        (999, "999 B"),
        (1_500, "1.5 KB"),
        (640_000_000, "640.0 MB"),
        (12_300_000_000, "12.3 GB"),
    ];
    for (bytes, text) in table {
        assert_eq!(size(bytes), text);
    }
}

fn paired_facts() -> Facts {
    Facts {
        app: "0.1.0 (debug build)".into(),
        os: "Windows 11 (10.0.22631.4460), x86_64".into(),
        data_dir: Some(r"C:\Users\someone\AppData\Roaming\dev.rommdeck\rommdeck".into()),
        log_levels: Some(logging::DEFAULT_LEVELS.into()),
        paired: true,
        server: Some(ServerFacts {
            urls: vec![
                "https://romm.home.lan:8443".into(),
                "http://192.168.1.20:8080".into(),
            ],
            version: Some("5.5.0".into()),
            online: true,
            library_ready: true,
            info: ServerInfo::from_json(serde_json::json!({
                "SYSTEM": {"VERSION": "5.5.0"},
                "SAVE_SYNC": {"SNAPSHOT_RETENTION": 10},
            }))
            .ok(),
            device_id: Some("dev-42".into()),
            paired_at: Some("2026-11-29T09:00:00Z".into()),
            last_refresh_at: None,
            last_full_sync_at: Some("2026-11-29T09:05:00Z".into()),
        }),
        library_roots: vec![RootFacts {
            path: r"C:\Users\someone\Games\RommDeck".into(),
            free_bytes: 12_300_000_000,
            used_by_games: 2_100_000_000,
        }],
        emulators: vec![EmulatorFacts {
            id: "retroarch".into(),
            name: "RetroArch".into(),
            location: r"C:\RetroArch-Win64\retroarch.exe".into(),
            user_added: false,
            config_file: Some(r"C:\RetroArch-Win64\retroarch.cfg".into()),
            config_exists: true,
            config_read: true,
            saves: Some(SaveFacts {
                folder: Some(r"C:\Users\someone\RetroArch\saves".into()),
                from_config: true,
                beside_content: false,
                sort_by_core: true,
                sort_by_content: false,
            }),
            issues: vec!["RetroArch's save folder can't be read".into()],
        }],
        not_found: vec!["Dolphin".into(), "PPSSPP".into()],
        counts: vec![
            ("Installs".into(), "installed 4, downloading 1".into()),
            ("Open save conflicts".into(), "1".into()),
        ],
        ..Facts::default()
    }
}

#[test]
fn the_summary_says_what_a_bug_report_needs_and_nothing_secret() {
    let now = Utc.with_ymd_and_hms(2026, 11, 30, 10, 15, 0).unwrap();
    let facts = paired_facts();
    let text = windows_redactions().apply(&summary(&facts, now));
    for expected in [
        "Created 2026-11-30T10:15:00Z.",
        "Version: 0.1.0 (debug build)",
        "OS: Windows 11 (10.0.22631.4460), x86_64",
        "Mode: RomM",
        r"Data folder: ~\AppData\Roaming\dev.rommdeck\rommdeck",
        "Log levels: warn,rd_=info",
        "Paired: yes",
        "Address: https://<server>:8443 (a host name)",
        "Other addresses: 1",
        "Version: 5.5.0",
        "Last refresh: never",
        "Device id: dev-42",
        "Save sync: channels and snapshots (5.5)",
        "Snapshots kept per channel: 10",
        r"~\Games\RommDeck (12.3 GB free, 2.1 GB of games)",
        "RetroArch [retroarch], detected",
        r"Location: C:\RetroArch-Win64\retroarch.exe",
        r"Config: C:\RetroArch-Win64\retroarch.cfg (read)",
        r"Saves: ~\RetroArch\saves (from the config)",
        "Sort saves by core: yes; by content folder: no; beside the content: no",
        "Issue: RetroArch's save folder can't be read",
        "Not installed: Dolphin, PPSSPP",
        "Installs: installed 4, downloading 1",
        "Open save conflicts: 1",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in\n{text}");
    }
    for hidden in ["romm.home.lan", "192.168.1.20", "someone"] {
        assert!(!text.contains(hidden), "{hidden:?} leaked in\n{text}");
    }

    let unpaired = summary(&Facts::default(), now);
    assert!(unpaired.contains("Paired: no"), "{unpaired}");
    assert!(
        unpaired.contains("Log levels: logging is off"),
        "{unpaired}"
    );
    assert!(!unpaired.contains("Address:"), "{unpaired}");
    let demo = summary(
        &Facts {
            demo_mode: true,
            ..Facts::default()
        },
        now,
    );
    assert!(demo.contains("Mode: demo (built-in sample library, no server)"));
    assert!(!demo.contains("Library folders") && !demo.contains("Emulators"));
    assert!(unpaired.contains("Library folders\n  none"), "{unpaired}");
}

fn unzip(path: &Path) -> Vec<(String, String)> {
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut entry = zip.by_index(i).unwrap();
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            (entry.name().unwrap().into_owned(), text)
        })
        .collect()
}

#[test]
fn an_export_zips_the_redacted_summary_and_logs() {
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    // A rotated file from earlier, then lines written through the real
    // subscriber.
    fs::create_dir_all(&logs).unwrap();
    fs::write(
        logs.join(logging::rotated_name(1)),
        "older line from C:\\Users\\someone\\x\n",
    )
    .unwrap();
    fs::write(logs.join("notes.txt"), "not a log").unwrap();
    let file = RotatingFile::new(&logs, MAX_FILE_BYTES, KEEP_ROTATED).unwrap();
    let (_, levels, _) = logging::choose_levels(None);
    tracing::subscriber::with_default(logging::subscriber(file, levels), || {
        tracing::info!(
            target: "rd_core::adapters::locator",
            session = 7,
            "session end: save file C:\\Users\\someone\\RetroArch\\saves\\Sky Garden (USA).srm exists"
        );
        tracing::warn!(
            target: "rd_core::pairing",
            "https://romm.home.lan:8443/api/heartbeat refused Bearer rmm_0123456789abcdef"
        );
    });

    let dest = dir.path().join("out");
    let now = Utc.with_ymd_and_hms(2026, 11, 30, 10, 15, 0).unwrap();
    let r = windows_redactions();
    let path = export(&summary(&paired_facts(), now), &r, &logs, &dest, now).unwrap();
    assert_eq!(path, dest.join("RommDeck-diagnostics-20261130T101500Z.zip"));
    let entries = unzip(&path);
    let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        ["summary.txt", "logs/rommdeck.log", "logs/rommdeck.1.log"]
    );
    let (_, summary_text) = &entries[0];
    assert!(summary_text.contains("Address: https://<server>:8443"));
    let (_, current) = &entries[1];
    assert!(
        current.contains(
            r"INFO rd_core::adapters::locator: session end: save file ~\RetroArch\saves\Sky Garden (USA).srm exists session=7"
        ),
        "{current}"
    );
    assert!(
        current.contains(
            "WARN rd_core::pairing: https://<server>:8443/api/heartbeat refused Bearer <redacted>"
        ),
        "{current}"
    );
    assert_eq!(entries[2].1, "older line from ~\\x\n");
    for (name, text) in &entries {
        for hidden in ["romm.home.lan", "someone", "rmm_0123"] {
            assert!(!text.contains(hidden), "{hidden:?} in {name}:\n{text}");
        }
    }

    // A second export in the same second gets its own name.
    let again = export("s", &r, &logs, &dest, now).unwrap();
    assert_eq!(
        again,
        dest.join("RommDeck-diagnostics-20261130T101500Z-2.zip")
    );
}

#[test]
fn an_export_without_logs_says_so_and_a_blocked_destination_fails() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc.with_ymd_and_hms(2026, 11, 30, 10, 15, 0).unwrap();
    let r = Redactions::default();
    let path = export("summary\n", &r, &dir.path().join("none"), dir.path(), now).unwrap();
    let entries = unzip(&path);
    assert_eq!(entries.len(), 1);
    assert!(
        entries[0].1.contains("No log files were found"),
        "{entries:?}"
    );

    // The destination is a file: nothing is written.
    let blocked = dir.path().join("blocked");
    fs::write(&blocked, "").unwrap();
    assert!(export("s", &r, dir.path(), &blocked, now).is_err());
    // A folder named like a log is not a log.
    let logs = dir.path().join("logs");
    fs::create_dir_all(logs.join("rommdeck.log")).unwrap();
    let path = export("s", &r, &logs, &dir.path().join("out"), now).unwrap();
    assert_eq!(unzip(&path).len(), 1);
}
