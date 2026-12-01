//! Onboarding (design 05 §5.5) and the setup it shares with Settings: the
//! wizard's steps and where a run resumes, the library-folder picker's
//! checks (02 §2.5), the Android check that RetroArch keeps saves where
//! RommDeck can read them (04 §4.4, proposal P11), the first sync's
//! progress, and renaming this device in RomM (02 §2.3).
//!
//! The decisions are pure functions with table-driven tests
//! ([`resume`], [`root_problem`], [`retroarch_verdict`], [`pick_install_root`]);
//! the `Core` commands gather the facts.

use std::path::{Path, PathBuf};

use rd_emu::catalog::SaveProfile;
use rd_emu::save::SaveContext;
use rd_library::roots;
use rd_model::{Os, RootId};

use crate::error::{CoreError, Result};
use crate::platform::readable_by_emulators;
use crate::views::SyncProgress;
use crate::{Core, settings};

/// Set once the wizard finished on this install.
pub const ONBOARDING_DONE: &str = "onboarding_done";
/// The library folder new downloads go to (a `library_root` id), once the
/// user picked one.
pub const DEFAULT_ROOT: &str = "library_root_default";
/// The RetroArch save folder the user confirmed (P11), when RommDeck cannot
/// read RetroArch's settings.
pub const RETROARCH_CONFIRMED: &str = "retroarch_saves_confirmed";

/// Below this much free space a folder is flagged (not refused).
pub const LOW_SPACE_BYTES: u64 = 4 << 30;

// ------------------------------------------------------------------ steps

/// The wizard's steps, in order. Step 6 of the design, Displays, arrives
/// with multi-display support (Milestone 3) and is not offered yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Language, light or dark, the look.
    Welcome,
    /// The server's address, checked.
    Server,
    /// QR code plus code (or a pasted token).
    Pair,
    /// Where games go. On Android this asks for all-files access first.
    Library,
    /// Detected players; on Android the RetroArch save-folder check.
    Emulators,
    /// A progress card, then Home.
    FirstSync,
}

/// Every step, in order (the same on every OS; Android adds checks inside
/// Library and Emulators).
pub const STEPS: [Step; 6] = [
    Step::Welcome,
    Step::Server,
    Step::Pair,
    Step::Library,
    Step::Emulators,
    Step::FirstSync,
];

/// Where onboarding opens at start-up, or `None` for Home:
/// - not paired: from the start (a sign-out also comes back here);
/// - paired and finished once: Home;
/// - paired, never finished, but the library already synced: Home (an
///   install that was set up before the wizard had these steps);
/// - paired, never finished, library not synced yet: the step after
///   pairing (the app was closed mid-way).
pub fn resume(paired: bool, done: bool, library_ready: bool) -> Option<Step> {
    match (paired, done, library_ready) {
        (false, _, _) => Some(Step::Welcome),
        (true, true, _) | (true, false, true) => None,
        (true, false, false) => Some(Step::Library),
    }
}

impl Core {
    /// Where onboarding resumes ([`resume`]), or `None` for Home.
    pub fn onboarding_resume(&self) -> Result<Option<Step>> {
        let status = self.status();
        Ok(resume(
            status.paired,
            self.onboarding_completed()?,
            status.library_ready,
        ))
    }

    /// The wizard has finished once on this install. After pairing, the
    /// wizard goes on to the library step unless it has.
    pub fn onboarding_completed(&self) -> Result<bool> {
        Ok(self
            .shared
            .with_db(|c| settings::get::<bool>(c, ONBOARDING_DONE))?
            .unwrap_or(false))
    }

    /// The wizard reached Home.
    pub fn finish_onboarding(&self) -> Result<()> {
        self.shared
            .with_db(|c| settings::set(c, ONBOARDING_DONE, &true))
    }

    /// The first library sync: whether it finished, and its progress.
    pub fn first_sync(&self) -> FirstSyncView {
        let status = self.status();
        FirstSyncView {
            ready: status.library_ready,
            syncing: self.shared.is_syncing(),
            online: status.online,
            progress: self.shared.library_progress(),
        }
    }
}

/// The First sync step's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstSyncView {
    /// The first sync has finished.
    pub ready: bool,
    pub syncing: bool,
    pub online: bool,
    pub progress: Option<SyncProgress>,
}

// ---------------------------------------------------------- library folder

/// What is known about a folder the user may pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootFacts {
    pub empty: bool,
    pub exists: bool,
    pub is_dir: bool,
    /// RommDeck can create files there (or in the nearest existing folder
    /// above it, which it would create the folder in).
    pub writable: bool,
    /// Other apps can open files there ([`readable_by_emulators`]).
    pub readable_by_emulators: bool,
    /// Android shared storage, which needs all-files access.
    pub needs_all_files_access: bool,
    /// Whether RommDeck has all-files access (`None` where there is no
    /// such permission).
    pub all_files_access: Option<bool>,
}

/// Why a folder cannot hold the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootProblem {
    Empty,
    /// Emulators could not open games there (Android app-private storage).
    HiddenFromEmulators,
    /// Android: RommDeck needs all-files access first.
    NeedsAccess,
    /// Something that is not a folder is in the way.
    NotAFolder,
    /// RommDeck cannot write there.
    NotWritable,
}

/// The first problem that stops a folder being used, if any.
pub fn root_problem(f: &RootFacts) -> Option<RootProblem> {
    if f.empty {
        Some(RootProblem::Empty)
    } else if !f.readable_by_emulators {
        Some(RootProblem::HiddenFromEmulators)
    } else if f.needs_all_files_access && f.all_files_access == Some(false) {
        Some(RootProblem::NeedsAccess)
    } else if f.exists && !f.is_dir {
        Some(RootProblem::NotAFolder)
    } else if !f.writable {
        Some(RootProblem::NotWritable)
    } else {
        None
    }
}

/// What the library-folder picker shows about a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCheck {
    pub path: String,
    pub exists: bool,
    /// Free space on its volume (measured at the nearest existing folder).
    pub free_bytes: Option<u64>,
    /// Under [`LOW_SPACE_BYTES`] free.
    pub low_space: bool,
    pub problem: Option<RootProblem>,
    /// The problem, said for the user.
    pub message: Option<String>,
    /// Android shared storage: the folder needs all-files access.
    pub needs_all_files_access: bool,
    /// Already one of the library folders (its id).
    pub root_id: Option<i64>,
    /// New downloads go here.
    pub is_default: bool,
}

/// A folder's problem, said for the user.
pub fn problem_message(p: RootProblem, os: Os) -> String {
    match p {
        RootProblem::Empty => "Choose a folder.".into(),
        RootProblem::HiddenFromEmulators => {
            "Emulators can't open games in this folder: Android keeps it private to one app. \
             Choose a folder in shared storage, such as /storage/emulated/0/RommDeck/Library."
                .into()
        }
        RootProblem::NeedsAccess => {
            "RommDeck needs \"All files access\" to keep games in shared storage, \
             where your emulators can open them."
                .into()
        }
        RootProblem::NotAFolder => "Something that is not a folder is already at that path.".into(),
        RootProblem::NotWritable => match os {
            Os::Android => "RommDeck can't write to this folder. Check that the storage is \
                            mounted and that RommDeck has all-files access."
                .into(),
            _ => "RommDeck can't write to this folder. Choose one you own.".into(),
        },
    }
}

/// The nearest folder at or above `path` that exists.
fn nearest_existing(path: &Path) -> Option<&Path> {
    let mut probe = path;
    loop {
        if probe.exists() {
            return Some(probe);
        }
        probe = probe.parent()?;
    }
}

/// Whether a file can be created (and removed again) in `dir`.
fn can_write_in(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let probe = dir.join(format!(
        ".rommdeck-write-test-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Android shared storage (`/storage/...` or `/sdcard/...`).
fn in_shared_storage(os: Os, path: &Path) -> bool {
    os == Os::Android && (path.starts_with("/storage") || path.starts_with("/sdcard"))
}

/// Gather the facts about a folder (touches the disk: a probe file is
/// created and removed in the nearest existing folder).
pub fn root_facts(os: Os, path: &Path, all_files_access: Option<bool>) -> RootFacts {
    let empty = path.as_os_str().is_empty();
    let exists = !empty && path.exists();
    let writable = !empty && nearest_existing(path).map(can_write_in).unwrap_or(false);
    RootFacts {
        empty,
        exists,
        is_dir: path.is_dir(),
        writable,
        readable_by_emulators: readable_by_emulators(os, path),
        needs_all_files_access: in_shared_storage(os, path),
        all_files_access,
    }
}

/// The root new downloads go to: the one the user picked, while it exists
/// and emulators can read it; else the default folder when it is a root;
/// else the first usable root. `None` when there are none (the core then
/// adds the default folder, `roots::ensure_default`).
pub fn pick_install_root(
    roots: &[(i64, String)],
    default_dir: &Path,
    preferred: Option<i64>,
    usable: &dyn Fn(&Path) -> bool,
) -> Option<i64> {
    let ok = |id: i64| {
        roots
            .iter()
            .find(|(r, _)| *r == id)
            .filter(|(_, p)| usable(Path::new(p)))
            .map(|(r, _)| *r)
    };
    if let Some(id) = preferred.and_then(ok) {
        return Some(id);
    }
    let default = default_dir.to_string_lossy();
    let trimmed = default.trim_end_matches(['/', '\\']);
    roots
        .iter()
        .find(|(_, p)| p.trim_end_matches(['/', '\\']) == trimmed)
        .or_else(|| roots.iter().find(|(_, p)| usable(Path::new(p))))
        .map(|(id, _)| *id)
}

impl Core {
    fn root_rows(&self) -> Result<Vec<(i64, String)>> {
        self.shared.with_db(|c| {
            Ok(roots::list(c)
                .map_err(CoreError::from_anyhow)?
                .into_iter()
                .map(|r| (r.id, r.path))
                .collect())
        })
    }

    /// The library folder new downloads go to, if any is set up.
    pub fn default_library_root(&self) -> Result<Option<i64>> {
        let rows = self.root_rows()?;
        let preferred = self
            .shared
            .with_db(|c| settings::get::<i64>(c, DEFAULT_ROOT))?;
        let os = self.shared.os;
        Ok(pick_install_root(
            &rows,
            &self.shared.paths.default_library_dir,
            preferred,
            &|p| readable_by_emulators(os, p),
        ))
    }

    /// Check a folder for the library-folder picker.
    pub fn check_library_root(
        &self,
        path: &str,
        all_files_access: Option<bool>,
    ) -> Result<RootCheck> {
        let os = self.shared.os;
        let path = PathBuf::from(path.trim());
        let facts = root_facts(os, &path, all_files_access);
        let problem = root_problem(&facts);
        let free_bytes = if facts.empty {
            None
        } else {
            roots::free_bytes(&path).ok()
        };
        let text = path.to_string_lossy().into_owned();
        let normalized = text.trim_end_matches(['/', '\\']).to_owned();
        let rows = self.root_rows()?;
        let root_id = rows
            .iter()
            .find(|(_, p)| p.trim_end_matches(['/', '\\']) == normalized)
            .map(|(id, _)| *id);
        let default = self.default_library_root()?;
        Ok(RootCheck {
            path: text,
            exists: facts.exists,
            free_bytes,
            low_space: free_bytes.is_some_and(|b| b < LOW_SPACE_BYTES),
            problem,
            message: problem.map(|p| problem_message(p, os)),
            needs_all_files_access: facts.needs_all_files_access,
            root_id,
            is_default: root_id.is_some() && root_id == default,
        })
    }

    /// The folder onboarding proposes: the OS default (02 §2.5; on Android
    /// `/storage/emulated/0/RommDeck/Library`, chosen by the core), or the
    /// library folder already in use.
    pub fn library_root_proposal(&self, all_files_access: Option<bool>) -> Result<RootCheck> {
        let rows = self.root_rows()?;
        let path = match self.default_library_root()? {
            Some(id) => rows
                .into_iter()
                .find(|(r, _)| *r == id)
                .map(|(_, p)| PathBuf::from(p))
                .unwrap_or_else(|| self.shared.paths.default_library_dir.clone()),
            None => self.shared.paths.default_library_dir.clone(),
        };
        self.check_library_root(&path.to_string_lossy(), all_files_access)
    }

    /// Use a folder for new downloads: checked, created when missing,
    /// added to the library folders, and made the default. Returns its
    /// check afterwards.
    pub fn use_library_root(
        &self,
        path: &str,
        all_files_access: Option<bool>,
    ) -> Result<RootCheck> {
        let check = self.check_library_root(path, all_files_access)?;
        if let Some(message) = check.message {
            return Err(CoreError::Invalid(message));
        }
        let id = self.add_library_root(&check.path)?;
        self.set_default_library_root(id)?;
        self.check_library_root(&check.path, all_files_access)
    }

    /// Make a library folder the one new downloads go to.
    pub fn set_default_library_root(&self, root_id: i64) -> Result<()> {
        let known = self.root_rows()?.iter().any(|(id, _)| *id == root_id);
        if !known {
            return Err(CoreError::Invalid(format!("no library folder {root_id}")));
        }
        self.shared
            .with_db(|c| settings::set(c, DEFAULT_ROOT, &root_id))
    }
}

/// The install root for a download: the picked default when there is one,
/// else `roots::ensure_default` (which adds the default folder).
pub(crate) fn install_root(
    c: &rd_db::rusqlite::Connection,
    os: Os,
    default_dir: &Path,
) -> Result<RootId> {
    let usable = |p: &Path| readable_by_emulators(os, p);
    let rows: Vec<(i64, String)> = roots::list(c)
        .map_err(CoreError::from_anyhow)?
        .into_iter()
        .map(|r| (r.id, r.path))
        .collect();
    let preferred = settings::get::<i64>(c, DEFAULT_ROOT)?;
    if let Some(p) = preferred
        && pick_install_root(&rows, default_dir, Some(p), &usable) == Some(p)
    {
        return Ok(RootId(p));
    }
    roots::ensure_default(c, default_dir, &usable).map_err(CoreError::from_anyhow)
}

// --------------------------------------------------------- RetroArch (P11)

/// Where RetroArch keeps saves, as the Emulators step sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetroArchSaves {
    /// Not Android: RommDeck can read RetroArch's folders wherever they are.
    NotNeeded,
    NotInstalled,
    /// Saves and states are in shared storage RommDeck can read.
    Shared,
    /// Saves or states are in `Android/data` (or app-private storage),
    /// which other apps cannot read.
    Private,
    /// RommDeck could not read RetroArch's settings, so the folder is
    /// unknown.
    Unknown,
    /// The folder exists but RommDeck cannot read it.
    Unreadable {
        reason: String,
    },
    /// The settings are unreadable, but the user moved saves to the
    /// suggested folder and RommDeck can read it.
    Confirmed,
}

/// What is known about RetroArch on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetroArchFacts {
    pub os: Os,
    pub installed: bool,
    /// RommDeck found and read RetroArch's settings file.
    pub config_read: bool,
    /// The folders RetroArch uses (from its settings, else its defaults).
    pub saves_dir: Option<PathBuf>,
    pub states_dir: Option<PathBuf>,
    /// Why a folder that exists cannot be read.
    pub unreadable: Option<String>,
    /// The folder the user confirmed earlier, and whether it can be read.
    pub confirmed: Option<PathBuf>,
    pub confirmed_readable: bool,
}

/// The P11 verdict (04 §4.4).
pub fn retroarch_verdict(f: &RetroArchFacts) -> RetroArchSaves {
    if f.os != Os::Android {
        return RetroArchSaves::NotNeeded;
    }
    if !f.installed {
        return RetroArchSaves::NotInstalled;
    }
    let private = |d: &Option<PathBuf>| {
        d.as_deref()
            .is_some_and(|d| !readable_by_emulators(f.os, d))
    };
    if f.config_read && (private(&f.saves_dir) || private(&f.states_dir)) {
        return RetroArchSaves::Private;
    }
    if !f.config_read {
        return match (&f.confirmed, f.confirmed_readable) {
            (Some(_), true) => RetroArchSaves::Confirmed,
            _ => RetroArchSaves::Unknown,
        };
    }
    match &f.unreadable {
        Some(reason) => RetroArchSaves::Unreadable {
            reason: reason.clone(),
        },
        None => RetroArchSaves::Shared,
    }
}

/// The Emulators step's RetroArch card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetroArchCheck {
    pub status: RetroArchSaves,
    pub saves_dir: Option<PathBuf>,
    pub states_dir: Option<PathBuf>,
    /// RetroArch's settings file, when found.
    pub config_file: Option<PathBuf>,
    /// Where to move saves and states (shared storage).
    pub suggested_saves: Option<PathBuf>,
    pub suggested_states: Option<PathBuf>,
}

fn readable_dir(dir: &Path) -> std::result::Result<(), String> {
    std::fs::read_dir(dir)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", dir.display()))
}

impl Core {
    /// Where RetroArch keeps saves on this device (P11; Android only).
    pub fn retroarch_check(&self) -> Result<RetroArchCheck> {
        let env = &self.shared.env;
        let installs = self.shared.with_db(|c| env.installs(c))?;
        let found = installs.iter().find_map(|i| {
            env.emulator(&i.id)
                .filter(|e| e.save_profile == SaveProfile::RetroArch)
                .map(|e| (e, i))
        });
        let confirmed = self
            .shared
            .with_db(|c| settings::get::<String>(c, RETROARCH_CONFIRMED))?
            .map(PathBuf::from);
        let confirmed_readable = confirmed
            .as_deref()
            .is_some_and(|d| readable_dir(d).is_ok());
        let storage = env.host.primary_storage.clone();
        let mut check = RetroArchCheck {
            status: RetroArchSaves::NotInstalled,
            saves_dir: None,
            states_dir: None,
            config_file: None,
            suggested_saves: storage.as_ref().map(|s| s.join("RetroArch").join("saves")),
            suggested_states: storage.as_ref().map(|s| s.join("RetroArch").join("states")),
        };
        let mut facts = RetroArchFacts {
            os: env.os,
            installed: false,
            config_read: false,
            saves_dir: None,
            states_dir: None,
            unreadable: None,
            confirmed,
            confirmed_readable,
        };
        if let Some((emulator, install)) = found {
            let d = env.discover(emulator, &install.location);
            let ctx = SaveContext::from_discovered(&d);
            let saves = ctx
                .settings
                .savefile_directory
                .clone()
                .or(ctx.default_saves.clone());
            let states = ctx
                .settings
                .savestate_directory
                .clone()
                .or(ctx.default_states.clone());
            let unreadable = [&saves, &states]
                .into_iter()
                .flatten()
                .filter(|d| d.exists())
                .find_map(|d| readable_dir(d).err());
            if d.locations.default_saves.is_some() {
                check.suggested_saves = d.locations.default_saves.clone();
                check.suggested_states = d.locations.default_states.clone();
            }
            check.config_file = d.config.as_ref().and(d.locations.config_file.clone());
            check.saves_dir = saves.clone();
            check.states_dir = states.clone();
            facts.installed = true;
            facts.config_read = d.config.is_some();
            facts.saves_dir = saves;
            facts.states_dir = states;
            facts.unreadable = unreadable;
        }
        check.status = retroarch_verdict(&facts);
        Ok(check)
    }

    /// "I moved them": RetroArch's settings cannot be read, and the user
    /// set its save folder to the suggested one. The folders are created
    /// when missing (RetroArch writes into them), then checked readable,
    /// and the confirmation is kept.
    pub fn confirm_retroarch_saves(&self) -> Result<RetroArchCheck> {
        let check = self.retroarch_check()?;
        let Some(saves) = check.suggested_saves.clone() else {
            return Err(CoreError::Invalid(
                "there is no shared storage to keep RetroArch's saves in".into(),
            ));
        };
        for dir in [Some(&saves), check.suggested_states.as_ref()]
            .into_iter()
            .flatten()
        {
            if let Err(e) = std::fs::create_dir_all(dir) {
                return Err(CoreError::Invalid(format!(
                    "RommDeck can't create {}: {e}",
                    dir.display()
                )));
            }
        }
        readable_dir(&saves).map_err(|e| CoreError::Invalid(format!("RommDeck can't read {e}")))?;
        self.shared.with_db(|c| {
            settings::set(
                c,
                RETROARCH_CONFIRMED,
                &saves.to_string_lossy().into_owned(),
            )
        })?;
        self.retroarch_check()
    }
}

// ------------------------------------------------------------ device name

/// What renaming this device did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameOutcome {
    pub name: String,
    /// RomM has the new name too.
    pub on_server: bool,
    /// Why RomM does not have it yet, when it does not.
    pub message: Option<String>,
}

impl Core {
    /// Rename this device: kept here, and sent to RomM
    /// (`PUT /api/devices/{id}`) when paired and online. When RomM cannot
    /// be told, the name stays here and RomM gets it the next time this
    /// device pairs.
    pub async fn rename_device(&self, name: &str) -> Result<RenameOutcome> {
        self.set_device_name(name)?;
        let name = name.trim().to_owned();
        let Some(account) = self.shared.account() else {
            return Ok(RenameOutcome {
                name,
                on_server: false,
                message: Some("Saved on this device. RomM gets it when you pair.".into()),
            });
        };
        let n = name.clone();
        let sent = self
            .run(move |_s| async move {
                account
                    .client
                    .rename_device(&account.device_id, &n)
                    .await
                    .map_err(CoreError::from)
            })
            .await;
        Ok(match sent {
            Ok(_) => RenameOutcome {
                name,
                on_server: true,
                message: None,
            },
            Err(e) => {
                tracing::debug!(error = %e, "device rename not sent to RomM");
                if e.is_offline() {
                    self.shared.set_online(false);
                }
                RenameOutcome {
                    name,
                    on_server: false,
                    message: Some(format!(
                        "Saved on this device. RomM could not be told ({e}); it gets the new \
                         name the next time this device pairs."
                    )),
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumes_where_onboarding_left_off() {
        let cases = [
            // (paired, done, library ready) -> step
            ((false, false, false), Some(Step::Welcome)),
            ((false, true, true), Some(Step::Welcome)),
            ((true, true, false), None),
            ((true, true, true), None),
            ((true, false, true), None),
            ((true, false, false), Some(Step::Library)),
        ];
        for ((paired, done, ready), want) in cases {
            assert_eq!(resume(paired, done, ready), want, "{paired} {done} {ready}");
        }
        assert_eq!(STEPS.len(), 6, "Displays (step 6) arrives with M3");
    }

    #[test]
    fn says_why_a_folder_cannot_hold_the_library() {
        let ok = RootFacts {
            empty: false,
            exists: true,
            is_dir: true,
            writable: true,
            readable_by_emulators: true,
            needs_all_files_access: false,
            all_files_access: None,
        };
        use RootProblem::*;
        let cases = [
            (ok, None),
            (
                RootFacts {
                    exists: false,
                    is_dir: false,
                    ..ok
                },
                None,
            ),
            (RootFacts { empty: true, ..ok }, Some(Empty)),
            (
                RootFacts {
                    readable_by_emulators: false,
                    ..ok
                },
                Some(HiddenFromEmulators),
            ),
            // Private beats a missing permission: no permission fixes it.
            (
                RootFacts {
                    readable_by_emulators: false,
                    needs_all_files_access: true,
                    all_files_access: Some(false),
                    ..ok
                },
                Some(HiddenFromEmulators),
            ),
            (
                RootFacts {
                    needs_all_files_access: true,
                    all_files_access: Some(false),
                    writable: false,
                    ..ok
                },
                Some(NeedsAccess),
            ),
            (
                RootFacts {
                    needs_all_files_access: true,
                    all_files_access: Some(true),
                    ..ok
                },
                None,
            ),
            // Unknown permission: the write probe decides.
            (
                RootFacts {
                    needs_all_files_access: true,
                    all_files_access: None,
                    writable: false,
                    ..ok
                },
                Some(NotWritable),
            ),
            (
                RootFacts {
                    is_dir: false,
                    ..ok
                },
                Some(NotAFolder),
            ),
            (
                RootFacts {
                    writable: false,
                    ..ok
                },
                Some(NotWritable),
            ),
        ];
        for (facts, want) in cases {
            assert_eq!(root_problem(&facts), want, "{facts:?}");
        }
    }

    #[test]
    fn probes_real_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let new = tmp.path().join("a/b/Library");
        let f = root_facts(Os::Linux, &new, None);
        assert!(!f.exists && f.writable && f.readable_by_emulators);
        assert_eq!(root_problem(&f), None);
        let file = tmp.path().join("file");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(
            root_problem(&root_facts(Os::Linux, &file, None)),
            Some(RootProblem::NotAFolder)
        );
        // The probe leaves nothing behind.
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        let private = Path::new("/data/user/0/dev.rommdeck/files/Library");
        assert_eq!(
            root_problem(&root_facts(Os::Android, private, Some(true))),
            Some(RootProblem::HiddenFromEmulators)
        );
        let shared = Path::new("/storage/emulated/0/RommDeck/Library");
        let f = root_facts(Os::Android, shared, Some(false));
        assert!(f.needs_all_files_access);
        assert_eq!(root_problem(&f), Some(RootProblem::NeedsAccess));
    }

    #[test]
    fn picks_the_root_downloads_go_to() {
        let roots = vec![
            (1, "/data/user/0/app/Library".to_owned()),
            (2, "/storage/emulated/0/RommDeck/Library".to_owned()),
            (3, "/storage/ABCD-1234/Games".to_owned()),
        ];
        let usable = |p: &Path| readable_by_emulators(Os::Android, p);
        let default = Path::new("/storage/emulated/0/RommDeck/Library/");
        let cases = [
            (None, Some(2)),    // the default folder
            (Some(3), Some(3)), // the user's pick
            (Some(1), Some(2)), // a pick emulators cannot read is ignored
            (Some(9), Some(2)), // a pick that is gone
        ];
        for (preferred, want) in cases {
            assert_eq!(
                pick_install_root(&roots, default, preferred, &usable),
                want,
                "{preferred:?}"
            );
        }
        // Without the default folder: the first usable root; none at all.
        let other = Path::new("/storage/emulated/0/Elsewhere");
        assert_eq!(pick_install_root(&roots, other, None, &usable), Some(2));
        assert_eq!(pick_install_root(&roots[..1], other, None, &usable), None);
        assert_eq!(pick_install_root(&[], other, None, &usable), None);
    }

    #[test]
    fn retroarch_save_folder_verdicts() {
        let base = RetroArchFacts {
            os: Os::Android,
            installed: true,
            config_read: true,
            saves_dir: Some("/storage/emulated/0/RetroArch/saves".into()),
            states_dir: Some("/storage/emulated/0/RetroArch/states".into()),
            unreadable: None,
            confirmed: None,
            confirmed_readable: false,
        };
        let private: PathBuf = "/storage/emulated/0/Android/data/com.retroarch/files/saves".into();
        let cases = [
            (base.clone(), RetroArchSaves::Shared),
            (
                RetroArchFacts {
                    os: Os::Windows,
                    ..base.clone()
                },
                RetroArchSaves::NotNeeded,
            ),
            (
                RetroArchFacts {
                    installed: false,
                    ..base.clone()
                },
                RetroArchSaves::NotInstalled,
            ),
            (
                RetroArchFacts {
                    saves_dir: Some(private.clone()),
                    ..base.clone()
                },
                RetroArchSaves::Private,
            ),
            (
                RetroArchFacts {
                    states_dir: Some(private.clone()),
                    ..base.clone()
                },
                RetroArchSaves::Private,
            ),
            (
                RetroArchFacts {
                    config_read: false,
                    ..base.clone()
                },
                RetroArchSaves::Unknown,
            ),
            // Confirmed, but the folder went away: unknown again.
            (
                RetroArchFacts {
                    config_read: false,
                    confirmed: Some("/storage/emulated/0/RetroArch/saves".into()),
                    confirmed_readable: false,
                    ..base.clone()
                },
                RetroArchSaves::Unknown,
            ),
            (
                RetroArchFacts {
                    config_read: false,
                    confirmed: Some("/storage/emulated/0/RetroArch/saves".into()),
                    confirmed_readable: true,
                    ..base.clone()
                },
                RetroArchSaves::Confirmed,
            ),
            (
                RetroArchFacts {
                    unreadable: Some("denied".into()),
                    ..base.clone()
                },
                RetroArchSaves::Unreadable {
                    reason: "denied".into(),
                },
            ),
        ];
        for (facts, want) in cases {
            assert_eq!(retroarch_verdict(&facts), want, "{facts:?}");
        }
    }
}
