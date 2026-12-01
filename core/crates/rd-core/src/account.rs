//! The paired server: its record, the RomM client, the sync engine, the
//! library (mirror and artwork) and the download queue. Replaced on pairing,
//! dropped on sign-out (which stops its downloads; they resume from their
//! part files at the next pairing with the same server).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use rd_download::{DownloadEvent, DownloadManager};
use rd_model::{DeviceId, GameId, ServerId};
use rd_romm::{ClientConfig, RommClient, ServerInfo, ServerUrl};
use rd_sync::{SyncConfig, SyncEngine};
use tokio::sync::mpsc;

use crate::Shared;
use crate::adapters::{EmuSaveLocator, RommSaveServer};
use crate::art::Artwork;
use crate::error::{CoreError, Result};
use crate::library::Library;
use crate::server_record::ServerRecord;

pub struct Account {
    pub server_id: ServerId,
    pub record: Mutex<ServerRecord>,
    pub client: RommClient,
    pub device_id: DeviceId,
    pub sync: Arc<SyncEngine>,
    /// The engine's save locator, also used to log session-end lookups.
    pub locator: Arc<EmuSaveLocator>,
    pub library: Arc<Library>,
    pub downloads: DownloadManager,
    pub art: Artwork,
    /// Download events until [`Account::start`] takes them.
    download_events: Mutex<Option<mpsc::UnboundedReceiver<DownloadEvent>>>,
    /// Games whose detail was fetched from the server in this run.
    pub(crate) details_fetched: Mutex<HashSet<GameId>>,
    /// Play time on the server (all devices), in minutes, as last fetched.
    pub(crate) server_playtime: Mutex<HashMap<GameId, u32>>,
    /// Home layouts being viewed and edited, with their undo steps.
    pub(crate) home: crate::home::HomeMemory,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("server_id", &self.server_id)
            .field("client", &self.client)
            .finish_non_exhaustive()
    }
}

impl Account {
    /// Builds the services for a paired server. `client` must hold the token.
    pub(crate) fn new(shared: &Shared, record: ServerRecord, client: RommClient) -> Result<Self> {
        let server_id = record.id;
        let device_id = record
            .device_id
            .clone()
            .map(DeviceId)
            .ok_or_else(|| CoreError::Internal("the server record has no device id".into()))?;
        if client.cached_server_info().is_none()
            && let Ok(info) = ServerInfo::from_json(record.capabilities.clone())
        {
            // Offline at start: the stored heartbeat decides 5.4 or 5.5.
            client.set_server_info(info);
        }
        let library = Arc::new(Library::new(
            shared.db.clone(),
            client.clone(),
            server_id,
            shared.paths.media_dir(),
        ));
        let (tx, rx) = mpsc::unbounded_channel();
        let downloads = DownloadManager::new(
            shared.db.clone(),
            Arc::new(client.clone()),
            server_id,
            shared.paths.tmp_dir().join("downloads"),
            tx,
        );
        let art = Artwork::new(library.media().clone());
        let locator = Arc::new(EmuSaveLocator::new(
            shared.db.clone(),
            server_id,
            shared.env.clone(),
            library.clone(),
        ));
        let config = SyncConfig::new(
            server_id,
            device_id.0.clone(),
            shared.device_name(),
            shared.paths.vault_dir(),
        );
        let sync = SyncEngine::new(
            config,
            shared.db.clone(),
            Arc::new(RommSaveServer::new(client.clone())),
            locator.clone(),
        );
        Ok(Self {
            server_id,
            record: Mutex::new(record),
            client,
            device_id,
            sync: Arc::new(sync),
            locator,
            library,
            downloads,
            art,
            download_events: Mutex::new(Some(rx)),
            details_fetched: Mutex::new(HashSet::new()),
            server_playtime: Mutex::new(HashMap::new()),
            home: crate::home::HomeMemory::default(),
        })
    }

    /// Start the background parts (on the core's runtime): the download
    /// workers, the artwork fetcher and the download event forwarder. Later
    /// calls do nothing.
    pub(crate) fn start(self: &Arc<Self>, shared: &Arc<Shared>) {
        self.downloads.start();
        self.art.start(shared);
        if let Some(rx) = self.download_events.lock().ok().and_then(|mut r| r.take()) {
            tokio::spawn(crate::downloads::forward_events(
                Arc::downgrade(shared),
                Arc::downgrade(self),
                rx,
            ));
        }
    }

    /// Restores the signed-in server from its record and the keystore token.
    pub(crate) fn restore(
        shared: &Shared,
        record: ServerRecord,
        config: &ClientConfig,
    ) -> Result<Option<Self>> {
        let Some(key) = record.token_ref.clone() else {
            return Ok(None);
        };
        let token = match shared.creds.get(&key) {
            Ok(Some(t)) => t,
            Ok(None) => {
                tracing::warn!("the RomM token is missing from the keystore; pair again");
                return Ok(None);
            }
            Err(e) => {
                tracing::warn!(error = %e, "the keystore cannot be read; not signed in");
                return Ok(None);
            }
        };
        let Some(url) = record.url() else {
            return Ok(None);
        };
        let server = ServerUrl::parse(url)?;
        let client =
            RommClient::with_token(server, config.clone(), rd_romm::ApiToken::new(token)?)?;
        Ok(Some(Self::new(shared, record, client)?))
    }

    pub fn record(&self) -> ServerRecord {
        self.record
            .lock()
            .map(|r| r.clone())
            .unwrap_or_else(|p| p.into_inner().clone())
    }

    pub fn update_record(&self, f: impl FnOnce(&mut ServerRecord)) {
        let mut guard = self.record.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut guard);
    }
}
