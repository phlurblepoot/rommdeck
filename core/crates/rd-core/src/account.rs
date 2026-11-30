//! The paired server: its record, the RomM client, the sync engine and the
//! library port. Replaced on pairing, dropped on sign-out.

use std::sync::{Arc, Mutex};

use rd_model::{DeviceId, ServerId};
use rd_romm::{ClientConfig, RommClient, ServerInfo, ServerUrl};
use rd_sync::{SyncConfig, SyncEngine};

use crate::Shared;
use crate::adapters::{EmuSaveLocator, RommSaveServer};
use crate::error::{CoreError, Result};
use crate::library::{self, LibraryPort};
use crate::server_record::ServerRecord;

pub struct Account {
    pub server_id: ServerId,
    pub record: Mutex<ServerRecord>,
    pub client: RommClient,
    pub device_id: DeviceId,
    pub sync: Arc<SyncEngine>,
    pub library: Arc<dyn LibraryPort>,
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
        let library: Arc<dyn LibraryPort> = Arc::from(library::connect(
            shared.db.clone(),
            client.clone(),
            server_id,
        ));
        let locator = EmuSaveLocator::new(
            shared.db.clone(),
            server_id,
            shared.env.clone(),
            library.clone(),
        );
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
            Arc::new(locator),
        );
        Ok(Self {
            server_id,
            record: Mutex::new(record),
            client,
            device_id,
            sync: Arc::new(sync),
            library,
        })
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
