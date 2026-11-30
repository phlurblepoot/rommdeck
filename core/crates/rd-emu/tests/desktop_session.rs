//! End to end on Linux: detect a dummy "emulator" (`/bin/sh`) from a catalog,
//! choose it, plan the launch, record the session, start it with the desktop
//! launcher, and end the session from the `ProcessExited` signal.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use chrono::Utc;
use rd_db::rusqlite::Connection;
use rd_emu::detect::{detect_desktop, load_installs, store_detected};
use rd_emu::host::{HostEnv, RealFs};
use rd_emu::session::{EndReason, EndedSession, NewSession, SessionFate, SessionId};
use rd_emu::{
    Catalog, GameFiles, LaunchPlan, Locations, Preferences, SessionOptions, SessionTracker,
    TrackerConfig, plan_launch, select_player,
};
use rd_model::{GameId, Os, ServerId};
use rd_platform::desktop::DesktopLauncher;
use rd_platform::{AppLauncher, LaunchHandle, SessionSignal, signals};

const PLATFORM: &str = "id: snes\nname: SNES\nplayers:\n  - { player: custom.shell }\n";

/// A player whose "emulation" is a shell script: it writes a save next to the
/// game and exits with code 3, or sleeps when the game's name says so.
const SHELL: &str = r#"
id: custom.shell
name: Shell
save_label: emulator
save_profile: none
save_extension: srm
linux:
  path_names: [sh]
  args:
    - "-c"
    - 'case "$1" in *Sleepy*) exec sleep 30;; esac; printf saved > "$1.srm"; exit 3'
    - rd-dummy
    - "{rom.dir}/{rom.stem}"
  env: { RD_ROM: "{rom.path}" }
capabilities:
  accepts_archives: false
  wants_m3u: false
  display_selection: { linux: none }
"#;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    conn: Connection,
    catalog: Catalog,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let mut conn = rd_db::open(root.join("rommdeck.db")).unwrap();
    let catalog = Catalog::from_yaml(&[
        ("platforms/snes.yaml", PLATFORM),
        ("emulators/custom.shell.yaml", SHELL),
    ])
    .unwrap();

    let mut host = HostEnv::new(Os::Linux);
    host.path_dirs = vec!["/usr/bin".into(), "/bin".into()];
    let detected = detect_desktop(&catalog, &host, &RealFs);
    assert_eq!(detected.len(), 1, "sh should be found on PATH");
    store_detected(&mut conn, &detected, Utc::now()).unwrap();
    Fixture {
        _dir: dir,
        root,
        conn,
        catalog,
    }
}

fn plan(f: &Fixture, game: &Path) -> LaunchPlan {
    let installed = load_installs(&f.conn, Os::Linux).unwrap();
    let selected = select_player(
        &f.catalog,
        Os::Linux,
        "snes",
        &Preferences::default(),
        &installed,
    )
    .expect("a player is installed");
    let install = installed
        .iter()
        .find(|i| i.id == selected.player.emulator)
        .unwrap();
    let plan = plan_launch(
        &f.catalog,
        &selected.player,
        Os::Linux,
        &install.location,
        &GameFiles::single(game),
        &Locations::default(),
        &SessionOptions {
            display: None,
            session_dir: f.root.join("tmp/session"),
        },
    )
    .unwrap();
    plan.write_session_files().unwrap();
    plan
}

fn begin(f: &Fixture, tracker: &SessionTracker, plan: &LaunchPlan) -> SessionId {
    tracker
        .begin(
            &f.conn,
            &NewSession {
                server_id: ServerId(1),
                game_id: GameId(42),
                player_id: plan.player.id(),
                display_key: None,
                process: None,
                android_display_id: None,
            },
        )
        .unwrap()
}

/// Feeds signals to the tracker until the session with `pid` ends.
fn wait_for_end(
    f: &Fixture,
    tracker: &SessionTracker,
    rx: &Receiver<SessionSignal>,
    pid: u32,
) -> (Option<i32>, Vec<EndedSession>) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let signal = rx.recv_timeout(left).expect("no exit signal in time");
        if let SessionSignal::ProcessExited { pid: p, code } = signal
            && p == pid
        {
            return (code, tracker.on_signal(&f.conn, &signal).unwrap());
        }
    }
    panic!("no exit signal for {pid}");
}

#[test]
fn a_game_session_runs_from_launch_to_exit() {
    let f = fixture();
    let game = f.root.join("roms/snes/Test Game (World).sfc");
    std::fs::create_dir_all(game.parent().unwrap()).unwrap();
    std::fs::write(&game, b"synthetic test rom").unwrap();
    let plan = plan(&f, &game);

    let tracker = SessionTracker::with_system_clock(TrackerConfig::default());
    let rx = signals::subscribe();
    let id = begin(&f, &tracker, &plan);
    let launcher = DesktopLauncher::new();
    let handle = launcher.launch(&plan.spec).unwrap();
    let LaunchHandle::Process { pid } = handle else {
        panic!("a desktop launch gives a pid");
    };
    let ended_on_attach = tracker.attach(&f.conn, id, &handle).unwrap();

    let (code, ended) = wait_for_end(&f, &tracker, &rx, pid);
    assert_eq!(code, Some(3));
    let ended: Vec<EndedSession> = ended_on_attach.into_iter().chain(ended).collect();
    assert_eq!(ended.len(), 1, "the session ends exactly once");
    assert_eq!(ended[0].id, id);
    assert_eq!(ended[0].reason, EndReason::Exited);
    assert!(tracker.open_sessions(&f.conn).unwrap().is_empty());

    // The "emulator" got the game and wrote its save.
    let save = f.root.join("roms/snes/Test Game (World).srm");
    assert_eq!(std::fs::read_to_string(save).unwrap(), "saved");
    assert_eq!(
        tracker.complete_save_work(&f.conn, id, true).unwrap(),
        SessionFate::Kept
    );
    assert!(tracker.pending_save_work(&f.conn).unwrap().is_empty());
}

#[test]
fn quitting_a_running_game_ends_its_session() {
    let f = fixture();
    let game = f.root.join("roms/snes/Sleepy Game.sfc");
    std::fs::create_dir_all(game.parent().unwrap()).unwrap();
    std::fs::write(&game, b"synthetic test rom").unwrap();
    let plan = plan(&f, &game);

    let tracker = SessionTracker::with_system_clock(TrackerConfig::default());
    let rx = signals::subscribe();
    let id = begin(&f, &tracker, &plan);
    let launcher = DesktopLauncher::new();
    let handle = launcher.launch(&plan.spec).unwrap();
    let LaunchHandle::Process { pid } = handle else {
        panic!("a desktop launch gives a pid");
    };
    assert_eq!(tracker.attach(&f.conn, id, &handle).unwrap(), None);
    tracker.heartbeat(&f.conn, id).unwrap();
    assert_eq!(tracker.open_sessions(&f.conn).unwrap().len(), 1);
    assert!(launcher.running().contains(&pid));

    launcher.request_quit(&handle, false).unwrap();
    let (code, ended) = wait_for_end(&f, &tracker, &rx, pid);
    assert_eq!(code, None, "ended by SIGTERM");
    assert_eq!(ended.len(), 1);
    // Quit at once and no save written: too short to keep.
    assert_eq!(
        tracker.complete_save_work(&f.conn, id, false).unwrap(),
        SessionFate::Discarded
    );
}
