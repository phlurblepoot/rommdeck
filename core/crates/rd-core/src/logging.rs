//! The log file (design 01 §1.8). Every `tracing` event that passes the
//! levels below becomes one plain-text line, `<UTC time> <LEVEL> <target>:
//! <message> <fields>`, in `<app data>/logs/` (design 01 §1.5). Settings →
//! About → Export diagnostics zips these files ([`crate::diagnostics`]).
//!
//! - **Files:** [`LOG_FILE`] is the current one. Before a line would take it
//!   past [`MAX_FILE_BYTES`] it becomes `rommdeck.1.log`, older ones move up
//!   to `rommdeck.4.log`, and the oldest is deleted, so the folder stays
//!   under 10 MB. Writes are synchronous: the lines before a crash are on
//!   disk.
//! - **Levels:** `info` for RommDeck's own crates (targets starting `rd_`),
//!   `warn` for dependencies. `ROMMDECK_LOG` replaces them, in
//!   `tracing_subscriber` target syntax: `warn,rd_=debug,rd_romm=trace`.
//!   Dependencies that use the `log` crate (rustls, keyring) arrive through
//!   `tracing-log` with the target `log`, so they also need `log=<level>`.
//! - **Android:** the same lines also go to logcat, tag [`LOGCAT_TAG`].
//! - **Panics** are logged (message and location, no backtrace) before the
//!   previous panic hook runs.
//!
//! Tokens are never logged, and server addresses only below `info`. The
//! export still scrubs both, and the user's home folder.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use tracing::Subscriber;
use tracing_log::AsLog;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::{self, MakeWriter};
use tracing_subscriber::layer::SubscriberExt;

/// The current log file in the logs folder.
pub const LOG_FILE: &str = "rommdeck.log";
/// A log file is rotated before it would grow past this.
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// Rotated files kept besides the current one.
pub const KEEP_ROTATED: usize = 4;
/// The default levels: `info` for RommDeck's crates, `warn` for the rest.
pub const DEFAULT_LEVELS: &str = "warn,rd_=info";
/// Environment variable that replaces [`DEFAULT_LEVELS`].
pub const LEVELS_ENV: &str = "ROMMDECK_LOG";
/// The logcat tag of the core's lines (`adb logcat -s RommDeckCore`).
pub const LOGCAT_TAG: &str = "RommDeckCore";

/// The levels in use, once [`init`] has run.
static LEVELS: OnceLock<String> = OnceLock::new();
/// Set by the first [`init`], whatever its outcome.
static STARTED: Mutex<bool> = Mutex::new(false);

/// Starts logging into `logs_dir` (created when missing). Only the first
/// call in a process does anything; later ones return `Ok(false)`. Fails
/// when the folder or file cannot be opened, or when another global
/// subscriber is already installed.
pub fn init(logs_dir: &Path) -> io::Result<bool> {
    let mut started = STARTED.lock().unwrap_or_else(PoisonError::into_inner);
    if *started {
        return Ok(false);
    }
    // A failure is not retried: the next app_start would fail the same way.
    *started = true;
    let requested = std::env::var(LEVELS_ENV).ok();
    let (spec, levels, rejected) = choose_levels(requested.as_deref());
    let file = RotatingFile::new(logs_dir, MAX_FILE_BYTES, KEEP_ROTATED)?;
    tracing::subscriber::set_global_default(subscriber(file, levels)).map_err(io::Error::other)?;
    // `log` records too. Fails when another `log` logger is set; then they
    // go wherever that one sends them.
    let _ = tracing_log::LogTracer::builder()
        .with_max_level(LevelFilter::current().as_log())
        .init();
    log_panics();
    let _ = LEVELS.set(spec.clone());
    tracing::info!(
        "RommDeck {} ({} build) on {} {}, log levels {spec}",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    if let Some(bad) = rejected {
        tracing::warn!("ignoring {LEVELS_ENV}={bad:?}: not a valid level list");
    }
    Ok(true)
}

/// The level list in use, once logging has started.
pub fn levels() -> Option<&'static str> {
    LEVELS.get().map(String::as_str)
}

/// The levels to use: `requested` when it parses, else [`DEFAULT_LEVELS`]
/// (and the rejected text, to report once logging works).
pub fn choose_levels(requested: Option<&str>) -> (String, Targets, Option<String>) {
    let default = || {
        DEFAULT_LEVELS
            .parse::<Targets>()
            .expect("the default levels parse")
    };
    match requested.map(str::trim).filter(|r| !r.is_empty()) {
        None => (DEFAULT_LEVELS.to_owned(), default(), None),
        Some(r) => match r.parse::<Targets>() {
            Ok(t) => (r.to_owned(), t, None),
            Err(_) => (DEFAULT_LEVELS.to_owned(), default(), Some(r.to_owned())),
        },
    }
}

/// The subscriber [`init`] installs: `levels`, then one line per event into
/// `file` (and logcat on Android).
pub fn subscriber(file: RotatingFile, levels: Targets) -> impl Subscriber + Send + Sync {
    let file_layer = fmt::layer().with_writer(file);
    #[cfg(target_os = "android")]
    let logcat_layer = fmt::layer()
        .without_time()
        .with_level(false)
        .with_writer(logcat::Logcat);
    #[cfg(not(target_os = "android"))]
    let logcat_layer = tracing_subscriber::layer::Identity::new();
    tracing_subscriber::registry()
        .with(levels)
        .with(file_layer)
        .with(logcat_layer)
}

/// Panics are logged first, then handled as before (by flutter_rust_bridge's hook).
fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        tracing::error!(target: "panic", thread = thread.name().unwrap_or("unnamed"), "{info}");
        previous(info);
    }));
}

/// The name of the `n`th rotated file (`rommdeck.1.log` is the newest).
pub fn rotated_name(n: usize) -> String {
    format!("rommdeck.{n}.log")
}

struct OpenLog {
    file: File,
    /// Bytes in the file, as far as rotation is concerned.
    len: u64,
}

/// [`LOG_FILE`] in a folder, rotated by size: before a write would take it
/// past `max_bytes`, it becomes `rommdeck.1.log` and up to `keep` older files
/// are kept. A fmt layer writes each event with one `write_all`, so lines are
/// never split across files.
pub struct RotatingFile {
    dir: PathBuf,
    max_bytes: u64,
    keep: usize,
    open: Mutex<Option<OpenLog>>,
}

impl RotatingFile {
    /// Opens (or creates) the current file for appending.
    pub fn new(dir: &Path, max_bytes: u64, keep: usize) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let log = Self {
            dir: dir.to_owned(),
            max_bytes,
            keep: keep.max(1),
            open: Mutex::new(None),
        };
        let first = log.open_current()?;
        *log.open.lock().unwrap_or_else(PoisonError::into_inner) = Some(first);
        Ok(log)
    }

    fn open_current(&self) -> io::Result<OpenLog> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(LOG_FILE))?;
        let len = file.metadata()?.len();
        Ok(OpenLog { file, len })
    }

    /// `rommdeck.log` → `rommdeck.1.log` → … → `rommdeck.<keep>.log`; the
    /// oldest is deleted. The current file must be closed (Windows).
    fn rotate(&self) -> io::Result<()> {
        let rotated = |n: usize| self.dir.join(rotated_name(n));
        match fs::remove_file(rotated(self.keep)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        for n in (1..self.keep).rev() {
            match fs::rename(rotated(n), rotated(n + 1)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        fs::rename(self.dir.join(LOG_FILE), rotated(1))
    }

    /// Appends one formatted event, rotating first when it would not fit.
    pub fn append(&self, bytes: &[u8]) -> io::Result<()> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let full = open
            .as_ref()
            .is_some_and(|o| o.len > 0 && o.len + bytes.len() as u64 > self.max_bytes);
        let mut rotate_failed = false;
        if full {
            *open = None;
            rotate_failed = self.rotate().is_err();
        }
        let log = match open.as_mut() {
            Some(log) => log,
            None => {
                let mut log = self.open_current()?;
                // Something holds the files (an editor on Windows): keep
                // appending, and try again only after another full file.
                if rotate_failed {
                    log.len = 0;
                }
                open.insert(log)
            }
        };
        log.file.write_all(bytes)?;
        log.len += bytes.len() as u64;
        Ok(())
    }
}

/// One event's writer for [`RotatingFile`].
pub struct FileWriter<'a>(&'a RotatingFile);

impl Write for FileWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.append(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for RotatingFile {
    type Writer = FileWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        FileWriter(self)
    }
}

/// Logcat output (Android): each event is one `__android_log_write` call.
#[cfg(target_os = "android")]
mod logcat {
    use std::ffi::{CStr, CString, c_char, c_int};
    use std::io;

    use tracing::{Level, Metadata};
    use tracing_subscriber::fmt::MakeWriter;

    const TAG: &CStr = c"RommDeckCore";
    const _: () = assert!(TAG.to_bytes().len() == super::LOGCAT_TAG.len());

    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }

    /// `android.util.Log` priorities.
    fn priority(level: &Level) -> c_int {
        match *level {
            Level::TRACE => 2,
            Level::DEBUG => 3,
            Level::INFO => 4,
            Level::WARN => 5,
            Level::ERROR => 6,
        }
    }

    pub struct Logcat;

    pub struct Line(c_int);

    impl io::Write for Line {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let text = String::from_utf8_lossy(buf);
            let text = CString::new(text.trim_end().replace('\0', " ")).unwrap_or_default();
            // SAFETY: both pointers are NUL-terminated strings that outlive the call.
            unsafe { __android_log_write(self.0, TAG.as_ptr(), text.as_ptr()) };
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Logcat {
        type Writer = Line;

        fn make_writer(&'a self) -> Line {
            Line(priority(&Level::INFO))
        }

        fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Line {
            Line(priority(meta.level()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(name)).unwrap_or_default()
    }

    #[test]
    fn levels_default_to_info_for_rommdeck_and_warn_for_dependencies() {
        use tracing::Level;
        let (_, levels, _) = choose_levels(None);
        // (target, level, written?)
        let table = [
            ("rd_core::sessions", Level::INFO, true),
            ("rd_core::adapters::locator", Level::INFO, true),
            ("rd_romm::client", Level::DEBUG, false),
            ("rd_bridge::api::app", Level::WARN, true),
            ("reqwest::connect", Level::INFO, false),
            ("hyper_util::client", Level::WARN, true),
            ("log", Level::WARN, true),
            ("log", Level::INFO, false),
            ("panic", Level::ERROR, true),
            ("rdx", Level::INFO, false),
        ];
        for (target, level, written) in table {
            assert_eq!(
                levels.would_enable(target, &level),
                written,
                "{target} at {level}"
            );
        }
    }

    #[test]
    fn the_environment_can_replace_the_levels() {
        use tracing::Level;
        // (ROMMDECK_LOG, spec in use, rejected?)
        let table = [
            (None, DEFAULT_LEVELS, false),
            (Some("  "), DEFAULT_LEVELS, false),
            (Some("warn,rd_romm=trace"), "warn,rd_romm=trace", false),
            (Some("rd_=nonsense"), DEFAULT_LEVELS, true),
        ];
        for (requested, spec, rejected) in table {
            let (used, _, bad) = choose_levels(requested);
            assert_eq!(
                (used.as_str(), bad.is_some()),
                (spec, rejected),
                "{requested:?}"
            );
        }
        let (_, levels, _) = choose_levels(Some("warn,rd_romm=trace"));
        assert!(levels.would_enable("rd_romm::client", &Level::TRACE));
        assert!(!levels.would_enable("rd_core", &Level::INFO));
    }

    #[test]
    fn events_become_plain_lines_with_time_level_and_target() {
        let dir = tempfile::tempdir().unwrap();
        let file = RotatingFile::new(dir.path(), MAX_FILE_BYTES, KEEP_ROTATED).unwrap();
        let (_, levels, _) = choose_levels(None);
        tracing::subscriber::with_default(subscriber(file, levels), || {
            tracing::info!(target: "rd_core::sessions", session = 3, "session end: no save");
            tracing::info!(target: "reqwest::connect", "hidden");
            tracing::warn!(target: "reqwest::connect", "shown");
            tracing::debug!(target: "rd_core::sessions", "hidden too");
        });
        let text = read(dir.path(), LOG_FILE);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        // 2026-11-30T10:15:00.123456Z  INFO rd_core::sessions: session end: no save session=3
        let (time, rest) = lines[0].split_once(' ').unwrap();
        assert!(time.ends_with('Z') && time.contains('T'), "{time}");
        assert!(
            rest.trim_start()
                .starts_with("INFO rd_core::sessions: session end: no save session=3"),
            "{rest}"
        );
        assert!(!text.contains('\u{1b}'), "no colour codes in the file");
        assert!(lines[1].contains("WARN reqwest::connect: shown"), "{text}");
    }

    #[test]
    fn the_file_rotates_by_size_and_keeps_a_bounded_number() {
        let dir = tempfile::tempdir().unwrap();
        // Room for two 10-byte lines per file, two rotated files.
        let log = RotatingFile::new(dir.path(), 20, 2).unwrap();
        for i in 0..9 {
            log.append(format!("line {i:03}\n").as_bytes()).unwrap();
        }
        // (file, content): the newest lines in the current file, the
        // oldest beyond `keep` deleted.
        let table = [
            (LOG_FILE.to_owned(), "line 008\n"),
            (rotated_name(1), "line 006\nline 007\n"),
            (rotated_name(2), "line 004\nline 005\n"),
            (rotated_name(3), ""),
        ];
        for (name, content) in table {
            assert_eq!(read(dir.path(), &name), content, "{name}");
        }
        let count = fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(count, 3);
    }

    #[test]
    fn reopening_appends_and_a_line_bigger_than_the_cap_is_still_written() {
        let dir = tempfile::tempdir().unwrap();
        {
            let log = RotatingFile::new(dir.path(), 20, 2).unwrap();
            log.append(b"first run\n").unwrap();
        }
        let log = RotatingFile::new(dir.path(), 20, 2).unwrap();
        log.append(b"second\n").unwrap();
        assert_eq!(read(dir.path(), LOG_FILE), "first run\nsecond\n");
        let big = "x".repeat(50) + "\n";
        log.append(big.as_bytes()).unwrap();
        assert_eq!(read(dir.path(), LOG_FILE), big);
        assert_eq!(read(dir.path(), &rotated_name(1)), "first run\nsecond\n");
    }

    #[test]
    fn init_runs_once() {
        let dir = tempfile::tempdir().unwrap();
        // The test process may already have a global subscriber; either way
        // a second call changes nothing and does not panic.
        let _ = init(dir.path());
        assert!(!init(dir.path()).unwrap());
        assert!(!init(&dir.path().join("other")).unwrap());
    }
}
