//! Search (`api::search`) and onboarding and setup (`api::setup`) for both
//! backends: the core's results mapped to DTOs, and the demo's, which use
//! the same pure rules (`rd_library::search`, `rd_core::onboarding`) over
//! the built-in sample library and a little state of its own.
//!
//! The demo plays an Android handheld: its library folder is in shared
//! storage and its RetroArch check asks the user to move saves (P11).
//! Signing out of the demo replays the whole wizard, so every step can be
//! seen; the real core goes straight to Home after pairing again.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use rd_core::onboarding::{self as ob, RetroArchSaves, RootFacts, RootProblem, Step};
use rd_core::search::{self as ls, Candidate, SearchText, Tier};
use rd_model::Os;

use crate::api::library::LibraryFolder;
use crate::api::search::*;
use crate::api::setup::*;
use crate::api::types::*;
use crate::backend::Backend;
use crate::core_backend::{game_tile, platform_tile};
use crate::demo::DemoBackend;
use crate::library_backend;

pub(crate) fn step_dto(s: Step) -> OnboardingStep {
    match s {
        Step::Welcome => OnboardingStep::Welcome,
        Step::Server => OnboardingStep::Server,
        Step::Pair => OnboardingStep::Pair,
        Step::Library => OnboardingStep::LibraryFolder,
        Step::Emulators => OnboardingStep::Emulators,
        Step::FirstSync => OnboardingStep::FirstSync,
    }
}

fn match_dto(t: Tier) -> SearchMatch {
    match t {
        Tier::Exact => SearchMatch::Exact,
        Tier::Prefix => SearchMatch::Prefix,
        Tier::InOrder => SearchMatch::InOrder,
        Tier::AnyOrder => SearchMatch::AnyOrder,
        Tier::OtherName => SearchMatch::OtherName,
        Tier::Elsewhere => SearchMatch::Elsewhere,
    }
}

fn problem_dto(p: RootProblem) -> RootProblemKind {
    match p {
        RootProblem::Empty => RootProblemKind::Empty,
        RootProblem::HiddenFromEmulators => RootProblemKind::HiddenFromEmulators,
        RootProblem::NeedsAccess => RootProblemKind::NeedsAccess,
        RootProblem::NotAFolder => RootProblemKind::NotAFolder,
        RootProblem::NotWritable => RootProblemKind::NotWritable,
    }
}

fn root_dto(c: ob::RootCheck) -> RootCheckInfo {
    RootCheckInfo {
        path: c.path,
        exists: c.exists,
        free_bytes: c.free_bytes,
        low_space: c.low_space,
        problem: c.problem.map(problem_dto),
        message: c.message,
        needs_all_files_access: c.needs_all_files_access,
        root_id: c.root_id,
        is_default: c.is_default,
    }
}

fn path_str(p: Option<std::path::PathBuf>) -> Option<String> {
    p.map(|p| p.to_string_lossy().into_owned())
}

fn retroarch_dto(c: ob::RetroArchCheck) -> RetroArchCheckInfo {
    RetroArchCheckInfo {
        status: match c.status {
            RetroArchSaves::NotNeeded => RetroArchSaveStatus::NotNeeded,
            RetroArchSaves::NotInstalled => RetroArchSaveStatus::NotInstalled,
            RetroArchSaves::Shared => RetroArchSaveStatus::Shared,
            RetroArchSaves::Private => RetroArchSaveStatus::Private,
            RetroArchSaves::Unknown => RetroArchSaveStatus::Unknown,
            RetroArchSaves::Unreadable { reason } => RetroArchSaveStatus::Unreadable { reason },
            RetroArchSaves::Confirmed => RetroArchSaveStatus::Confirmed,
        },
        saves_dir: path_str(c.saves_dir),
        states_dir: path_str(c.states_dir),
        config_file: path_str(c.config_file),
        suggested_saves: path_str(c.suggested_saves),
        suggested_states: path_str(c.suggested_states),
    }
}

fn progress_dto(p: rd_core::SyncProgress) -> SyncProgress {
    SyncProgress {
        done: p.done,
        total: p.total,
        label: p.label,
    }
}

fn core_filters(f: SearchFilters) -> ls::SearchFilters {
    ls::SearchFilters {
        platform_id: f.platform_id,
        installed_only: f.installed_only,
        favorites_only: f.favorites_only,
    }
}

// ---------- Search ----------

pub fn search(
    b: &Backend,
    text: &str,
    filters: SearchFilters,
    offset: u32,
    limit: u32,
) -> Result<SearchResults> {
    let started = Instant::now();
    let mut out = match b {
        Backend::Core(c) => {
            let v = c
                .core()
                .search(text, core_filters(filters), offset, limit)?;
            SearchResults {
                games: v.games.into_iter().map(game_tile).collect(),
                matches: v.tiers.into_iter().map(match_dto).collect(),
                total: v.total,
                offset,
                platforms: v.platforms.into_iter().map(platform_tile).collect(),
                collections: v
                    .collections
                    .into_iter()
                    .map(library_backend::folder)
                    .collect(),
                took_micros: 0,
            }
        }
        Backend::Demo(d) => demo_search(b, d, text, filters, offset, limit)?,
    };
    out.took_micros = started.elapsed().as_micros() as u64;
    Ok(out)
}

pub fn recent_searches(b: &Backend) -> Result<Vec<String>> {
    match b {
        Backend::Core(c) => Ok(c.core().recent_searches()?),
        Backend::Demo(d) => Ok(d.setup().lock()?.recent.clone()),
    }
}

pub fn remember_search(b: &Backend, text: &str) -> Result<Vec<String>> {
    match b {
        Backend::Core(c) => Ok(c.core().remember_search(text)?),
        Backend::Demo(d) => {
            let mut s = d.setup().lock()?;
            s.recent =
                rd_core::search::remember_recent(&s.recent, text, rd_core::search::RECENT_LIMIT);
            Ok(s.recent.clone())
        }
    }
}

pub fn clear_recent_searches(b: &Backend) -> Result<()> {
    match b {
        Backend::Core(c) => Ok(c.core().clear_recent_searches()?),
        Backend::Demo(d) => {
            d.setup().lock()?.recent.clear();
            Ok(())
        }
    }
}

/// The demo's search: the sample games whose name, platform or genres
/// hold every term (as the index would), ranked by the core's rules.
fn demo_search(
    b: &Backend,
    d: &DemoBackend,
    text: &str,
    filters: SearchFilters,
    offset: u32,
    limit: u32,
) -> Result<SearchResults> {
    let parsed = SearchText::parse(text);
    let empty = SearchResults {
        games: Vec::new(),
        matches: Vec::new(),
        total: 0,
        offset,
        platforms: Vec::new(),
        collections: Vec::new(),
        took_micros: 0,
    };
    if parsed.is_empty() {
        return Ok(empty);
    }
    let q = LibraryQuery {
        platform_id: filters.platform_id,
        collection_id: None,
        search: None,
        installed_only: filters.installed_only,
        favorites_only: filters.favorites_only,
        played: None,
        genre: None,
        sort: LibrarySort::Name,
        reverse: false,
    };
    let games = d.select(&q)?;
    let mut ranked = Vec::new();
    let mut tiles = std::collections::HashMap::new();
    for g in games {
        let indexed = format!(
            "{} {} {} {}",
            g.tile.name,
            g.tile.platform_name,
            g.tile.platform_slug,
            g.genres.join(" ")
        );
        if ls::rank_names([indexed.as_str()], &parsed).is_none() {
            continue;
        }
        let installed = matches!(g.tile.install, InstallStatus::Installed);
        let c = Candidate {
            id: g.tile.id,
            name: g.tile.name.clone(),
            alternative_names: "[]".into(),
            yours: installed || g.tile.favorite || g.tile.last_played.is_some(),
        };
        ranked.push(ls::rank(&c, &parsed));
        tiles.insert(g.tile.id, g.tile);
    }
    let total = ranked.len() as u32;
    let end = (offset as usize).saturating_add(limit as usize);
    let keep = end.min(ranked.len());
    ls::sort_ranked(&mut ranked, keep);
    let page: Vec<_> = ranked.into_iter().take(end).skip(offset as usize).collect();
    let first = offset == 0;
    let platforms = if first && filters.platform_id.is_none() {
        ls::rank_named(
            d.platforms()?,
            &parsed,
            |p| vec![p.name.clone(), p.slug.clone()],
            |p| &p.name,
        )
    } else {
        Vec::new()
    };
    let collections: Vec<LibraryFolder> = if first {
        ls::rank_named(
            library_backend::folders(b)?.collections,
            &parsed,
            |f| f.name.clone().into_iter().collect(),
            |f| f.name.as_deref().unwrap_or_default(),
        )
    } else {
        Vec::new()
    };
    Ok(SearchResults {
        matches: page.iter().map(|r| match_dto(r.tier)).collect(),
        games: page.iter().filter_map(|r| tiles.remove(&r.id)).collect(),
        total,
        platforms,
        collections,
        ..empty
    })
}

// ---------- The wizard ----------

pub fn onboarding_status(b: &Backend) -> Result<OnboardingStatus> {
    let (step, completed) = match b {
        Backend::Core(c) => (
            c.core().onboarding_resume()?,
            c.core().onboarding_completed()?,
        ),
        // The demo's library is always ready: a demo that has not finished
        // the wizard continues after pairing.
        Backend::Demo(d) => {
            let paired = d.status()?.paired;
            let done = d.setup().lock()?.onboarding_done;
            (ob::resume(paired, done, false), done)
        }
    };
    Ok(OnboardingStatus {
        resume: step.map(step_dto),
        completed,
    })
}

pub fn onboarding_finish(b: &Backend) -> Result<()> {
    match b {
        Backend::Core(c) => Ok(c.core().finish_onboarding()?),
        Backend::Demo(d) => {
            d.setup().lock()?.onboarding_done = true;
            Ok(())
        }
    }
}

/// How long the demo's first sync takes.
const DEMO_SYNC: Duration = Duration::from_secs(4);

pub fn first_sync(b: &Backend) -> Result<FirstSyncStatus> {
    match b {
        Backend::Core(c) => {
            let v = c.core().first_sync();
            Ok(FirstSyncStatus {
                ready: v.ready,
                syncing: v.syncing,
                online: v.online,
                progress: v.progress.map(progress_dto),
            })
        }
        Backend::Demo(d) => {
            let platforms = d.platforms()?;
            let total: u32 = platforms.iter().map(|p| p.game_count).sum();
            let mut s = d.setup().lock()?;
            if s.onboarding_done {
                return Ok(FirstSyncStatus {
                    ready: true,
                    syncing: false,
                    online: true,
                    progress: None,
                });
            }
            let started = *s.first_sync_started.get_or_insert_with(Instant::now);
            let f = (started.elapsed().as_secs_f32() / DEMO_SYNC.as_secs_f32()).min(1.0);
            let done = (total as f32 * f) as u32;
            let label = platforms
                .get(((platforms.len() as f32 * f) as usize).min(platforms.len().saturating_sub(1)))
                .map(|p| p.name.clone())
                .unwrap_or_default();
            Ok(FirstSyncStatus {
                ready: f >= 1.0,
                syncing: f < 1.0,
                online: true,
                progress: (f < 1.0).then_some(SyncProgress { done, total, label }),
            })
        }
    }
}

pub async fn pair_cancel(b: &Backend) -> Result<bool> {
    match b {
        Backend::Core(c) => Ok(c.core().pair_cancel().await?),
        Backend::Demo(d) => d.pair_cancel(),
    }
}

// ---------- Library folders ----------

fn demo_check(d: &DemoBackend, path: &str, access: Option<bool>) -> Result<RootCheckInfo> {
    let path = path.trim();
    let p = Path::new(path);
    let facts = RootFacts {
        empty: path.is_empty(),
        exists: false,
        is_dir: false,
        writable: true,
        readable_by_emulators: rd_core::platform::readable_by_emulators(Os::Android, p),
        needs_all_files_access: path.starts_with("/storage"),
        all_files_access: access,
    };
    let problem = ob::root_problem(&facts);
    let s = d.setup().lock()?;
    let root_id = s
        .roots
        .iter()
        .find(|(_, r)| r.trim_end_matches('/') == path.trim_end_matches('/'))
        .map(|(id, _)| *id);
    Ok(RootCheckInfo {
        path: path.to_owned(),
        exists: root_id.is_some(),
        free_bytes: (!facts.empty).then_some(96 << 30),
        low_space: false,
        problem: problem.map(problem_dto),
        message: problem.map(|p| ob::problem_message(p, Os::Android)),
        needs_all_files_access: facts.needs_all_files_access,
        root_id,
        is_default: root_id.is_some() && root_id == s.default_root,
    })
}

pub fn root_proposal(b: &Backend, access: Option<bool>) -> Result<RootCheckInfo> {
    match b {
        Backend::Core(c) => Ok(root_dto(c.core().library_root_proposal(access)?)),
        Backend::Demo(d) => {
            let path = {
                let s = d.setup().lock()?;
                s.default_root
                    .and_then(|id| s.roots.iter().find(|(r, _)| *r == id))
                    .map(|(_, p)| p.clone())
                    .unwrap_or_else(|| DEMO_LIBRARY.to_owned())
            };
            demo_check(d, &path, access)
        }
    }
}

pub fn check_root(b: &Backend, path: &str, access: Option<bool>) -> Result<RootCheckInfo> {
    match b {
        Backend::Core(c) => Ok(root_dto(c.core().check_library_root(path, access)?)),
        Backend::Demo(d) => demo_check(d, path, access),
    }
}

pub fn use_root(b: &Backend, path: &str, access: Option<bool>) -> Result<RootCheckInfo> {
    match b {
        Backend::Core(c) => Ok(root_dto(c.core().use_library_root(path, access)?)),
        Backend::Demo(d) => {
            let check = demo_check(d, path, access)?;
            if let Some(m) = check.message {
                return Err(anyhow!(m));
            }
            {
                let mut s = d.setup().lock()?;
                let id = match check.root_id {
                    Some(id) => id,
                    None => {
                        let id = s.roots.iter().map(|(id, _)| *id).max().unwrap_or(0) + 1;
                        s.roots.push((id, check.path.clone()));
                        id
                    }
                };
                s.default_root = Some(id);
            }
            demo_check(d, &check.path, access)
        }
    }
}

pub fn default_root(b: &Backend) -> Result<Option<i64>> {
    match b {
        Backend::Core(c) => Ok(c.core().default_library_root()?),
        Backend::Demo(d) => Ok(d.setup().lock()?.default_root),
    }
}

pub fn set_default_root(b: &Backend, id: i64) -> Result<()> {
    match b {
        Backend::Core(c) => Ok(c.core().set_default_library_root(id)?),
        Backend::Demo(d) => {
            let mut s = d.setup().lock()?;
            if !s.roots.iter().any(|(r, _)| *r == id) {
                return Err(anyhow!("no library folder {id}"));
            }
            s.default_root = Some(id);
            Ok(())
        }
    }
}

// ---------- RetroArch (P11) ----------

const DEMO_STORAGE: &str = "/storage/emulated/0";
const DEMO_LIBRARY: &str = "/storage/emulated/0/RommDeck/Library";

fn demo_retroarch(confirmed: bool) -> RetroArchCheckInfo {
    RetroArchCheckInfo {
        status: if confirmed {
            RetroArchSaveStatus::Confirmed
        } else {
            RetroArchSaveStatus::Unknown
        },
        saves_dir: None,
        states_dir: None,
        config_file: None,
        suggested_saves: Some(format!("{DEMO_STORAGE}/RetroArch/saves")),
        suggested_states: Some(format!("{DEMO_STORAGE}/RetroArch/states")),
    }
}

pub fn retroarch_check(b: &Backend) -> Result<RetroArchCheckInfo> {
    match b {
        Backend::Core(c) => Ok(retroarch_dto(c.core().retroarch_check()?)),
        Backend::Demo(d) => Ok(demo_retroarch(d.setup().lock()?.retroarch_confirmed)),
    }
}

pub fn retroarch_confirm(b: &Backend) -> Result<RetroArchCheckInfo> {
    match b {
        Backend::Core(c) => Ok(retroarch_dto(c.core().confirm_retroarch_saves()?)),
        Backend::Demo(d) => {
            d.setup().lock()?.retroarch_confirmed = true;
            Ok(demo_retroarch(true))
        }
    }
}

// ---------- This device ----------

pub async fn rename_device(b: &Backend, name: &str) -> Result<RenameResult> {
    match b {
        Backend::Core(c) => {
            let r = c.core().rename_device(name).await?;
            Ok(RenameResult {
                name: r.name,
                on_server: r.on_server,
                message: r.message,
            })
        }
        Backend::Demo(d) => {
            let name = name.trim();
            if name.is_empty() {
                return Err(anyhow!("the device name is empty"));
            }
            d.setup().lock()?.device_name = name.to_owned();
            Ok(RenameResult {
                name: name.to_owned(),
                on_server: true,
                message: None,
            })
        }
    }
}

// ---------- The demo's state ----------

/// What the demo remembers for search and setup.
pub struct DemoSetupState {
    pub onboarding_done: bool,
    pub recent: Vec<String>,
    pub device_name: String,
    pub roots: Vec<(i64, String)>,
    pub default_root: Option<i64>,
    pub retroarch_confirmed: bool,
    pub first_sync_started: Option<Instant>,
}

pub struct DemoSetup(Mutex<DemoSetupState>);

impl Default for DemoSetup {
    fn default() -> Self {
        Self(Mutex::new(DemoSetupState {
            onboarding_done: true,
            recent: vec!["harbor".into(), "garden".into()],
            device_name: "Demo device".into(),
            roots: vec![(1, DEMO_LIBRARY.into())],
            default_root: Some(1),
            retroarch_confirmed: false,
            first_sync_started: None,
        }))
    }
}

impl DemoSetup {
    pub fn lock(&self) -> Result<std::sync::MutexGuard<'_, DemoSetupState>> {
        self.0
            .lock()
            .map_err(|_| anyhow!("demo setup state poisoned"))
    }

    /// Signing out of the demo replays the whole wizard.
    pub fn signed_out(&self) {
        if let Ok(mut s) = self.0.lock() {
            s.onboarding_done = false;
            s.first_sync_started = None;
            s.retroarch_confirmed = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::types::StartConfig;

    /// A demo backend in a folder that is removed when the test ends.
    fn demo() -> (Backend, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let backend = Backend::start(StartConfig {
            data_dir: dir.path().to_string_lossy().into_owned(),
            default_library_dir: dir.path().join("Library").to_string_lossy().into_owned(),
            demo_mode: true,
        })
        .unwrap();
        (backend, dir)
    }

    #[test]
    fn demo_search_ranks_groups_and_filters() {
        let (b, _dir) = demo();
        let all = SearchFilters {
            platform_id: None,
            installed_only: false,
            favorites_only: false,
        };
        let r = search(&b, "garden", all, 0, 20).unwrap();
        let names: Vec<_> = r.games.iter().map(|g| g.name.as_str()).collect();
        // "Garden Detective" starts with the word; the others have it later.
        assert_eq!(
            names,
            vec!["Garden Detective", "Brick Garden", "Sky Garden"]
        );
        assert_eq!(r.matches[0], SearchMatch::Prefix);
        assert_eq!(r.total, 3);
        // Platforms by name or slug.
        let r = search(&b, "snes", all, 0, 20).unwrap();
        assert_eq!(r.platforms.len(), 1);
        assert_eq!(r.games.len(), 5);
        // A filter; nothing to search for.
        let gba = SearchFilters {
            platform_id: Some(4),
            ..all
        };
        assert!(search(&b, "garden", gba, 0, 20).unwrap().games.is_empty());
        assert_eq!(search(&b, "   ", all, 0, 20).unwrap().total, 0);
        // Paging.
        let p = search(&b, "garden", all, 1, 1).unwrap();
        assert_eq!(p.games[0].name, "Brick Garden");
        assert!(p.platforms.is_empty());
    }

    /// Settings reads the device name and the folders under one lock (a
    /// second lock in the same statement deadlocked the demo's Settings).
    #[test]
    fn demo_settings_answer_and_follow_setup() {
        let (b, _dir) = demo();
        let Backend::Demo(d) = &b else { unreachable!() };
        let (tx, rx) = std::sync::mpsc::channel();
        let settings = std::thread::scope(|scope| {
            scope.spawn(|| tx.send(d.settings()).unwrap());
            rx.recv_timeout(Duration::from_secs(5))
                .expect("settings() returns")
        })
        .unwrap();
        assert_eq!(settings.device_name.as_deref(), Some("Demo device"));
        assert_eq!(settings.library_roots.len(), 1);
        d.add_library_root("/storage/ABCD-1234/Games/").unwrap();
        d.add_library_root("/storage/ABCD-1234/Games").unwrap();
        d.setup().lock().unwrap().device_name = "Handheld".into();
        let settings = d.settings().unwrap();
        assert_eq!(settings.device_name.as_deref(), Some("Handheld"));
        assert_eq!(settings.library_roots.len(), 2);
        assert!(d.add_library_root("  ").is_err());
    }

    #[test]
    fn demo_recent_searches_and_setup() {
        let (b, _dir) = demo();
        assert_eq!(recent_searches(&b).unwrap(), vec!["harbor", "garden"]);
        assert_eq!(
            remember_search(&b, "Garden").unwrap(),
            vec!["Garden", "harbor"]
        );
        clear_recent_searches(&b).unwrap();
        assert!(recent_searches(&b).unwrap().is_empty());

        // The demo starts at Home; signing out replays the wizard.
        let s = onboarding_status(&b).unwrap();
        assert!(s.resume.is_none() && s.completed);
        let Backend::Demo(d) = &b else { unreachable!() };
        d.sign_out().unwrap();
        let s = onboarding_status(&b).unwrap();
        assert_eq!(s.resume, Some(OnboardingStep::Welcome));
        assert!(!s.completed);
        assert!(!first_sync(&b).unwrap().ready);
        onboarding_finish(&b).unwrap();
        assert!(first_sync(&b).unwrap().ready);

        // Library folders: app-private storage is refused.
        let bad = check_root(&b, "/data/user/0/app/Library", Some(true)).unwrap();
        assert_eq!(bad.problem, Some(RootProblemKind::HiddenFromEmulators));
        assert!(use_root(&b, "/data/user/0/app/Library", Some(true)).is_err());
        let sd = use_root(&b, "/storage/ABCD-1234/Games", Some(true)).unwrap();
        assert!(sd.is_default && sd.root_id == Some(2));
        assert_eq!(default_root(&b).unwrap(), Some(2));
        assert_eq!(
            root_proposal(&b, Some(true)).unwrap().path,
            "/storage/ABCD-1234/Games"
        );
        let no_access = check_root(&b, DEMO_LIBRARY, Some(false)).unwrap();
        assert_eq!(no_access.problem, Some(RootProblemKind::NeedsAccess));

        // RetroArch (P11).
        assert_eq!(
            retroarch_check(&b).unwrap().status,
            RetroArchSaveStatus::Unknown
        );
        assert_eq!(
            retroarch_confirm(&b).unwrap().status,
            RetroArchSaveStatus::Confirmed
        );
    }
}
