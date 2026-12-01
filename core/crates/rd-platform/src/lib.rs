//! Traits for OS services and their per-OS implementations (design 01 §1.6).
//!
//! Domain crates depend on these traits, never on an OS API directly, so they
//! can be tested with the in-memory fakes defined here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub use rd_model::Os;

pub mod android;
#[cfg(not(target_os = "android"))]
pub mod desktop;
pub mod device;

/// Folders the app uses. Provided by the host (Flutter) at start-up, because
/// only it knows the platform's app-data and documents locations.
#[derive(Debug, Clone)]
pub struct AppPaths {
    /// Private app data: database, media cache, vault, logs.
    pub data_dir: PathBuf,
    /// Suggested default library root for downloaded games.
    pub default_library_dir: PathBuf,
}

impl AppPaths {
    pub fn database(&self) -> PathBuf {
        self.data_dir.join("rommdeck.db")
    }
    pub fn media_dir(&self) -> PathBuf {
        self.data_dir.join("media")
    }
    pub fn vault_dir(&self) -> PathBuf {
        self.data_dir.join("vault")
    }
    pub fn tmp_dir(&self) -> PathBuf {
        self.data_dir.join("tmp")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }
}

/// Secret storage backed by the OS keystore (Windows Credential Manager,
/// Android Keystore, Apple Keychain, Secret Service).
pub trait CredentialStore: Send + Sync {
    fn get(&self, key: &str) -> anyhow::Result<Option<String>>;
    fn set(&self, key: &str, secret: &str) -> anyhow::Result<()>;
    fn delete(&self, key: &str) -> anyhow::Result<()>;
}

/// In-memory credential store for tests.
#[derive(Default)]
pub struct MemoryCredentialStore(Mutex<HashMap<String, String>>);

impl CredentialStore for MemoryCredentialStore {
    fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    fn set(&self, key: &str, secret: &str) -> anyhow::Result<()> {
        self.0
            .lock()
            .unwrap()
            .insert(key.to_owned(), secret.to_owned());
        Ok(())
    }
    fn delete(&self, key: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
pub mod keyring_store;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryCredentialStore::default();
        assert_eq!(s.get("k").unwrap(), None);
        s.set("k", "v").unwrap();
        assert_eq!(s.get("k").unwrap().as_deref(), Some("v"));
        s.delete("k").unwrap();
        assert_eq!(s.get("k").unwrap(), None);
    }
}

// ---------- Launching other apps (design 04) ----------

/// How to start an emulator. Built by `rd-emu` from the catalog; executed by an
/// [`AppLauncher`] implementation for the current OS.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LaunchSpec {
    /// Desktop: run a program.
    Process {
        program: PathBuf,
        args: Vec<String>,
        cwd: Option<PathBuf>,
        env: Vec<(String, String)>,
        /// Monitor to move the emulator's window to after start (desktop placement, design 04 §4.5).
        target_monitor: Option<MonitorRect>,
    },
    /// Android: start an activity with an explicit intent.
    AndroidIntent {
        package: String,
        activity: Option<String>,
        action: Option<String>,
        data_uri: Option<String>,
        mime_type: Option<String>,
        extras: Vec<(String, IntentExtra)>,
        /// e.g. "new-task", "clear-task", "clear-top", "grant-read-uri".
        flags: Vec<String>,
        /// `ActivityOptions.setLaunchDisplayId`; `None` = default display.
        display_id: Option<i32>,
    },
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum IntentExtra {
    String(String),
    Bool(bool),
    Int(i32),
    Long(i64),
    StringArray(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Identifies a started game session's process, for end detection.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LaunchHandle {
    /// Desktop: the root process id (Windows: plus a Job Object tracking the tree).
    Process { pid: u32 },
    /// Android: we only know which package we started.
    AndroidPackage { package: String },
}

/// Signals that a session may have ended (design 04 §4.7).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SessionSignal {
    /// Desktop: every process of the session exited.
    ProcessExited { pid: u32, code: Option<i32> },
    /// Android: RommDeck's activity on this display resumed / regained focus.
    LauncherResumed { display_id: i32 },
    /// Android, with Usage Access: the package left the foreground.
    PackageLeftForeground { package: String },
}

/// Starts emulators for the current OS.
pub trait AppLauncher: Send + Sync {
    fn launch(&self, spec: &LaunchSpec) -> anyhow::Result<LaunchHandle>;
    /// Ask the game to close gracefully (desktop: close its windows); `force` kills it.
    fn request_quit(&self, handle: &LaunchHandle, force: bool) -> anyhow::Result<()>;
}

/// Which of these Android packages are installed (implemented over JNI on Android).
pub trait PackageQuery: Send + Sync {
    fn installed(&self, packages: &[String]) -> anyhow::Result<Vec<String>>;
}

/// Process-wide channel for [`SessionSignal`]s. Platform glue publishes (for
/// example Android lifecycle callbacks over JNI); the session tracker subscribes.
pub mod signals {
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::SessionSignal;

    static SUBSCRIBERS: Mutex<Vec<Sender<SessionSignal>>> = Mutex::new(Vec::new());

    pub fn publish(signal: SessionSignal) {
        if let Ok(mut subs) = SUBSCRIBERS.lock() {
            subs.retain(|tx| tx.send(signal.clone()).is_ok());
        }
    }

    pub fn subscribe() -> Receiver<SessionSignal> {
        let (tx, rx) = channel();
        if let Ok(mut subs) = SUBSCRIBERS.lock() {
            subs.push(tx);
        }
        rx
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn subscribers_receive_published_signals() {
            let rx = subscribe();
            publish(SessionSignal::LauncherResumed { display_id: 0 });
            assert_eq!(
                rx.recv().unwrap(),
                SessionSignal::LauncherResumed { display_id: 0 }
            );
        }
    }
}
