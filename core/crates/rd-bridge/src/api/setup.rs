//! Onboarding (design 05 §5.5) and the setup Settings shares with it: the
//! wizard's steps and where it resumes, cancelling a pairing, the
//! library-folder picker (02 §2.5), the Android RetroArch save-folder check
//! (04 §4.4, P11), the first sync's progress, and renaming this device in
//! RomM (02 §2.3). The rules live in `rd_core::onboarding`; these are thin
//! wrappers and DTOs.

use anyhow::Result;
use flutter_rust_bridge::frb;

use super::app::backend;
use super::types::SyncProgress;
use crate::setup_backend;

// ---------- The wizard ----------

/// The wizard's steps, in order. Step 6 of the design (Displays) arrives
/// with Milestone 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome,
    Server,
    Pair,
    /// Where games go (the library-folder picker).
    LibraryFolder,
    Emulators,
    FirstSync,
}

/// Every step, in order.
#[frb(sync)]
pub fn onboarding_steps() -> Vec<OnboardingStep> {
    rd_core::onboarding::STEPS
        .iter()
        .map(|s| setup_backend::step_dto(*s))
        .collect()
}

/// Where the wizard stands.
#[derive(Debug, Clone)]
pub struct OnboardingStatus {
    /// Where onboarding opens at start-up, or none for Home: from the
    /// start when not paired; the step after pairing when the wizard never
    /// finished and the library has not synced yet.
    pub resume: Option<OnboardingStep>,
    /// The wizard has finished once on this install: pairing again (after
    /// signing out) goes straight to Home.
    pub completed: bool,
}

pub async fn onboarding_status() -> Result<OnboardingStatus> {
    setup_backend::onboarding_status(&*backend()?)
}

/// The wizard reached Home.
pub async fn onboarding_finish() -> Result<()> {
    setup_backend::onboarding_finish(&*backend()?)
}

/// The First sync step's card.
#[derive(Debug, Clone)]
pub struct FirstSyncStatus {
    /// The first library sync has finished.
    pub ready: bool,
    pub syncing: bool,
    pub online: bool,
    pub progress: Option<SyncProgress>,
}

pub async fn first_sync_status() -> Result<FirstSyncStatus> {
    setup_backend::first_sync(&*backend()?)
}

// ---------- Pairing ----------

/// Cancel the pairing in progress: polling stops at once and an answer
/// already on its way is dropped (`PairState::Cancelled`). True when one
/// was running.
pub async fn pair_cancel() -> Result<bool> {
    setup_backend::pair_cancel(&*backend()?).await
}

// ---------- Library folders ----------

/// Why a folder cannot hold the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootProblemKind {
    Empty,
    /// Emulators could not open games there (Android app-private storage).
    HiddenFromEmulators,
    /// Android: RommDeck needs all-files access first.
    NeedsAccess,
    NotAFolder,
    NotWritable,
}

/// What the library-folder picker shows about a folder.
#[derive(Debug, Clone)]
pub struct RootCheckInfo {
    pub path: String,
    pub exists: bool,
    /// Free space on its volume.
    pub free_bytes: Option<u64>,
    /// Under 4 GiB free.
    pub low_space: bool,
    pub problem: Option<RootProblemKind>,
    /// The problem, said for the user.
    pub message: Option<String>,
    /// Android shared storage: needs all-files access.
    pub needs_all_files_access: bool,
    /// Already one of the library folders.
    pub root_id: Option<i64>,
    /// New downloads go here.
    pub is_default: bool,
}

/// The folder onboarding proposes: the OS default (Android:
/// `/storage/emulated/0/RommDeck/Library`), or the one in use.
/// `all_files_access` is Android's permission (none elsewhere).
pub async fn library_root_proposal(all_files_access: Option<bool>) -> Result<RootCheckInfo> {
    setup_backend::root_proposal(&*backend()?, all_files_access)
}

/// Check a folder: writable, readable by emulators, free space.
pub async fn check_library_root(
    path: String,
    all_files_access: Option<bool>,
) -> Result<RootCheckInfo> {
    setup_backend::check_root(&*backend()?, &path, all_files_access)
}

/// Use a folder for new downloads: checked, created, added and made the
/// default. Fails with the check's message when it cannot be used.
pub async fn use_library_root(
    path: String,
    all_files_access: Option<bool>,
) -> Result<RootCheckInfo> {
    setup_backend::use_root(&*backend()?, &path, all_files_access)
}

/// The library folder new downloads go to (none before the first).
pub async fn default_library_root() -> Result<Option<i64>> {
    setup_backend::default_root(&*backend()?)
}

/// Make a library folder the one new downloads go to.
pub async fn set_default_library_root(root_id: i64) -> Result<()> {
    setup_backend::set_default_root(&*backend()?, root_id)
}

// ---------- RetroArch on Android (P11) ----------

/// Where RetroArch keeps saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetroArchSaveStatus {
    /// Not Android: nothing to check.
    NotNeeded,
    NotInstalled,
    /// In shared storage RommDeck can read.
    Shared,
    /// In `Android/data`, which other apps cannot read.
    Private,
    /// RetroArch's settings could not be read.
    Unknown,
    Unreadable {
        reason: String,
    },
    /// The user moved saves to the suggested folder, and it can be read.
    Confirmed,
}

#[derive(Debug, Clone)]
pub struct RetroArchCheckInfo {
    pub status: RetroArchSaveStatus,
    pub saves_dir: Option<String>,
    pub states_dir: Option<String>,
    pub config_file: Option<String>,
    /// Where to set Settings → Directory → Save Files / Save States.
    pub suggested_saves: Option<String>,
    pub suggested_states: Option<String>,
}

pub async fn retroarch_check() -> Result<RetroArchCheckInfo> {
    setup_backend::retroarch_check(&*backend()?)
}

/// "I've set it": creates the suggested folders when missing, checks
/// RommDeck can read them, and remembers the confirmation.
pub async fn retroarch_confirm_saves() -> Result<RetroArchCheckInfo> {
    setup_backend::retroarch_confirm(&*backend()?)
}

// ---------- This device ----------

/// What renaming did.
#[derive(Debug, Clone)]
pub struct RenameResult {
    pub name: String,
    /// RomM shows the new name too. When not, RomM gets it the next time
    /// this device pairs.
    pub on_server: bool,
    /// Why RomM could not be told (a technical error, shown as it is);
    /// None when it was, or when no server is paired.
    pub error: Option<String>,
}

/// Rename this device: kept here and sent to RomM (`PUT /api/devices/{id}`)
/// when paired and online.
pub async fn rename_device(name: String) -> Result<RenameResult> {
    setup_backend::rename_device(&*backend()?, &name).await
}
