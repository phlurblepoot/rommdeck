//! Backend selection. The demo backend serves built-in sample data so the UI can
//! be developed, screenshotted and tested without a server. The real backend
//! (rd-core) is added as a second variant when Milestone 1's core is wired.

use anyhow::{bail, Result};

use crate::api::types::*;
use crate::demo::DemoBackend;

pub enum Backend {
    Demo(DemoBackend),
}

macro_rules! dispatch {
    ($self:ident, $method:ident $(, $arg:expr)*) => {
        match $self {
            Backend::Demo(b) => b.$method($($arg),*),
        }
    };
}

impl Backend {
    pub fn start(config: StartConfig) -> Result<Self> {
        if config.demo_mode {
            return Ok(Backend::Demo(DemoBackend::new()));
        }
        bail!("The RomM backend is not connected yet in this build. Start RommDeck in demo mode.")
    }

    pub fn status(&self) -> Result<AppStatus> {
        dispatch!(self, status)
    }
    pub fn pair_check_server(&self, url: &str) -> Result<ServerCheck> {
        dispatch!(self, pair_check_server, url)
    }
    pub fn pair_start(&self, url: &str) -> Result<PairingCode> {
        dispatch!(self, pair_start, url)
    }
    pub fn pair_poll(&self) -> Result<PairState> {
        dispatch!(self, pair_poll)
    }
    pub fn pair_with_token(&self, url: &str, token: &str) -> Result<AppStatus> {
        dispatch!(self, pair_with_token, url, token)
    }
    pub fn sign_out(&self) -> Result<()> {
        dispatch!(self, sign_out)
    }
    pub fn library_refresh(&self) -> Result<()> {
        dispatch!(self, library_refresh)
    }
    pub fn home(&self) -> Result<HomeModel> {
        dispatch!(self, home)
    }
    pub fn platforms(&self) -> Result<Vec<PlatformTile>> {
        dispatch!(self, platforms)
    }
    pub fn library_page(&self, q: &LibraryQuery, offset: u32, limit: u32) -> Result<LibraryPage> {
        dispatch!(self, library_page, q, offset, limit)
    }
    pub fn game_detail(&self, id: i64) -> Result<GameDetail> {
        dispatch!(self, game_detail, id)
    }
    pub fn set_favorite(&self, id: i64, fav: bool) -> Result<()> {
        dispatch!(self, set_favorite, id, fav)
    }
    pub fn download_game(&self, id: i64, play: bool) -> Result<()> {
        dispatch!(self, download_game, id, play)
    }
    pub fn downloads(&self) -> Result<Vec<DownloadItem>> {
        dispatch!(self, downloads)
    }
    pub fn download_pause(&self, id: i64) -> Result<()> {
        dispatch!(self, download_pause, id)
    }
    pub fn download_resume(&self, id: i64) -> Result<()> {
        dispatch!(self, download_resume, id)
    }
    pub fn download_cancel(&self, id: i64) -> Result<()> {
        dispatch!(self, download_cancel, id)
    }
    pub fn uninstall_game(&self, id: i64) -> Result<()> {
        dispatch!(self, uninstall_game, id)
    }
    pub fn play_game(&self, id: i64, o: &PlayOptions) -> Result<PlayOutcome> {
        dispatch!(self, play_game, id, o)
    }
    pub fn resolve_conflict(&self, id: i64, c: ConflictChoiceDto) -> Result<PlayOutcome> {
        dispatch!(self, resolve_conflict, id, c)
    }
    pub fn pending_conflicts(&self) -> Result<Vec<ConflictInfo>> {
        dispatch!(self, pending_conflicts)
    }
    pub fn settings(&self) -> Result<SettingsModel> {
        dispatch!(self, settings)
    }
    pub fn add_library_root(&self, p: &str) -> Result<()> {
        dispatch!(self, add_library_root, p)
    }
    pub fn set_emulator_location(&self, id: &str, loc: &str) -> Result<()> {
        dispatch!(self, set_emulator_location, id, loc)
    }
    pub fn rescan_emulators(&self) -> Result<Vec<EmulatorInfo>> {
        dispatch!(self, rescan_emulators)
    }
}
