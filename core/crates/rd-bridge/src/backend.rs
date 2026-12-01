//! Backend selection. The demo backend serves built-in sample data so the UI can
//! be developed, screenshotted and tested without a server; the core backend
//! (`StartConfig.demo_mode = false`) runs everything through rd-core.
//!
//! Every method is async: the core backend awaits rd-core's commands, which
//! run on rd-core's own runtime; the demo backend answers at once.

use anyhow::Result;
use rd_platform::AppPaths;

use crate::api::types::*;
use crate::core_backend::CoreBackend;
use crate::demo::DemoBackend;

/// The app's folders from the host's start-up config.
pub fn paths(config: &StartConfig) -> AppPaths {
    AppPaths {
        data_dir: config.data_dir.clone().into(),
        // On Android the core picks shared storage: the UI's suggestion is
        // app-private there, and emulators cannot read it.
        default_library_dir: rd_core::platform::default_library_dir(
            rd_model::Os::current(),
            std::path::Path::new(&config.default_library_dir),
        ),
    }
}

pub enum Backend {
    Demo(DemoBackend),
    Core(CoreBackend),
}

macro_rules! dispatch {
    ($self:ident, $method:ident $(, $arg:expr)*) => {
        match $self {
            Backend::Demo(b) => b.$method($($arg),*),
            Backend::Core(b) => b.$method($($arg),*).await,
        }
    };
}

impl Backend {
    pub fn start(config: StartConfig) -> Result<Self> {
        if config.demo_mode {
            return Ok(Backend::Demo(DemoBackend::new(paths(&config))));
        }
        Ok(Backend::Core(CoreBackend::start(&config)?))
    }

    /// Appearance: preferences, design tokens and performance mode
    /// (`api::theme`). Both backends keep their own.
    pub fn appearance(&self) -> &rd_core::appearance::Appearance {
        match self {
            Backend::Demo(b) => b.appearance(),
            Backend::Core(b) => b.appearance(),
        }
    }

    pub async fn status(&self) -> Result<AppStatus> {
        dispatch!(self, status)
    }
    pub async fn pair_check_server(&self, url: &str) -> Result<ServerCheck> {
        dispatch!(self, pair_check_server, url)
    }
    pub async fn pair_start(&self, url: &str) -> Result<PairingCode> {
        dispatch!(self, pair_start, url)
    }
    pub async fn pair_poll(&self) -> Result<PairState> {
        dispatch!(self, pair_poll)
    }
    pub async fn pair_with_token(&self, url: &str, token: &str) -> Result<AppStatus> {
        dispatch!(self, pair_with_token, url, token)
    }
    pub async fn sign_out(&self) -> Result<()> {
        dispatch!(self, sign_out)
    }
    pub async fn library_refresh(&self) -> Result<()> {
        dispatch!(self, library_refresh)
    }
    pub async fn platforms(&self) -> Result<Vec<PlatformTile>> {
        dispatch!(self, platforms)
    }
    pub async fn library_page(
        &self,
        q: &LibraryQuery,
        offset: u32,
        limit: u32,
    ) -> Result<LibraryPage> {
        dispatch!(self, library_page, q, offset, limit)
    }
    pub async fn game_detail(&self, id: i64) -> Result<GameDetail> {
        dispatch!(self, game_detail, id)
    }
    pub async fn set_favorite(&self, id: i64, fav: bool) -> Result<()> {
        dispatch!(self, set_favorite, id, fav)
    }
    pub async fn download_game(&self, id: i64, play: bool) -> Result<()> {
        dispatch!(self, download_game, id, play)
    }
    pub async fn downloads(&self) -> Result<Vec<DownloadItem>> {
        dispatch!(self, downloads)
    }
    pub async fn download_pause(&self, id: i64) -> Result<()> {
        dispatch!(self, download_pause, id)
    }
    pub async fn download_resume(&self, id: i64) -> Result<()> {
        dispatch!(self, download_resume, id)
    }
    pub async fn download_cancel(&self, id: i64) -> Result<()> {
        dispatch!(self, download_cancel, id)
    }
    pub async fn uninstall_game(&self, id: i64) -> Result<()> {
        dispatch!(self, uninstall_game, id)
    }
    pub async fn play_game(&self, id: i64, o: &PlayOptions) -> Result<PlayOutcome> {
        dispatch!(self, play_game, id, o)
    }
    pub async fn resolve_conflict(&self, id: i64, c: ConflictChoiceDto) -> Result<PlayOutcome> {
        dispatch!(self, resolve_conflict, id, c)
    }
    pub async fn pending_conflicts(&self) -> Result<Vec<ConflictInfo>> {
        dispatch!(self, pending_conflicts)
    }
    pub async fn settings(&self) -> Result<SettingsModel> {
        dispatch!(self, settings)
    }
    pub async fn add_library_root(&self, p: &str) -> Result<()> {
        dispatch!(self, add_library_root, p)
    }
    pub async fn set_emulator_location(&self, id: &str, loc: &str) -> Result<()> {
        dispatch!(self, set_emulator_location, id, loc)
    }
    pub async fn rescan_emulators(&self) -> Result<Vec<EmulatorInfo>> {
        dispatch!(self, rescan_emulators)
    }
    pub async fn export_diagnostics(&self, dest_dir: &str) -> Result<String> {
        dispatch!(self, export_diagnostics, dest_dir)
    }
}
