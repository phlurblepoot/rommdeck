//! HTTP client for the RomM server API: auth, capability detection, library,
//! downloads, saves, play sessions.
//!
//! `rd-romm` is a typed async client for RomM 5.4 and 5.5 (design 02 §2.2).
//! It holds no database code: the library mirror (`rd-library`), the
//! downloader (`rd-download`) and save sync (`rd-sync`) build on it.
//!
//! # Getting started
//!
//! ```no_run
//! # async fn demo() -> rd_romm::Result<()> {
//! use rd_romm::{ClientConfig, DeviceAuthRequest, RommClient, ServerUrl};
//!
//! let server = ServerUrl::parse("romm.example.com")?;
//! let client = RommClient::new(server, ClientConfig::default())?;
//!
//! // Capabilities (public, no token needed).
//! let info = client.heartbeat().await?;
//! info.ensure_supported()?; // RomM 5.4.0 or newer
//!
//! // Pair with the device flow: show the code and a QR, then poll.
//! let auth = client
//!     .start_device_authorization(&DeviceAuthRequest::new("install-uuid", "AYN Thor"))
//!     .await?;
//! println!("Approve {} at {}", auth.user_code, auth.verification_url_complete(client.server()));
//! let paired = client.wait_for_device_token(&auth).await?;
//! client.set_token(Some(paired.token));
//! let me = client.current_user().await?;
//! # let _ = me; Ok(()) }
//! ```
//!
//! # Map of the API
//!
//! | Area | Calls |
//! |---|---|
//! | Setup | [`RommClient::new`], [`ClientConfig`], [`ServerUrl`], [`TrustPolicy`], [`fetch_certificate`] |
//! | Capabilities | [`RommClient::heartbeat`] → [`ServerInfo`] |
//! | Auth | [`RommClient::start_device_authorization`], [`RommClient::wait_for_device_token`], [`RommClient::exchange_pair_code`], [`RommClient::current_user`], [`RommClient::register_device`] |
//! | Library | [`RommClient::platforms`], [`RommClient::rom_id_index`], [`RommClient::roms_by_ids`], [`RommClient::fetch_roms`], [`RommClient::rom_detail`], [`RommClient::recently_played`], [`RommClient::collections`], [`RommClient::smart_collections`], [`RommClient::firmware`], the `*_identifiers` calls, [`RommClient::update_rom_user`] |
//! | Downloads | [`RommClient::download_rom_file`], [`RommClient::download_firmware`] → [`Download`] |
//! | Saves (5.4) | [`RommClient::negotiate`], [`RommClient::upload_save`], [`RommClient::download_save`], [`RommClient::confirm_save_downloaded`], [`RommClient::complete_sync_session`], [`RommClient::upload_state`], [`RommClient::download_state`] |
//! | Play time | [`RommClient::record_play_sessions`], [`RommClient::play_sessions`], [`RommClient::activity_heartbeat`] |
//! | Snapshots (5.5) | [`RommClient::channels`], [`RommClient::create_channel`], [`RommClient::push_snapshot`], [`RommClient::snapshot`], [`RommClient::snapshot_history`] |
//!
//! # Conventions
//!
//! - Every call returns [`Result`]; HTTP statuses map to [`RommError`]
//!   variants. A 404 means "missing or hidden": RomM answers both alike.
//! - At most four JSON API calls run at once per client; content downloads
//!   are not limited here (the download queue does that).
//! - Tokens never appear in `Debug` output or error messages.
//! - Timestamps are `DateTime<Utc>`; a zone-less value from the server is UTC.

pub mod auth;
pub mod capabilities;
pub mod client;
pub(crate) mod de;
pub mod download;
pub mod error;
pub mod ids;
pub mod library;
pub mod play;
pub mod saves;
pub mod server;
pub mod snapshots;
pub mod time;
pub mod tls;
pub mod upload;

pub use auth::{
    ApiToken, DEFAULT_SCOPES, Device, DeviceAuthRequest, DeviceAuthorization, DeviceCode,
    DevicePoll, DevicePollOptions, DeviceRegistration, DeviceToken, ExchangedToken,
    RegisteredDevice, User,
};
pub use capabilities::{MINIMUM_VERSION, RommVersion, ServerInfo};
pub use client::{ClientConfig, RommClient};
pub use de::Tri;
pub use download::{Download, DownloadKind, DownloadRequest, Validator};
pub use error::{Result, RommError, TlsFailure};
pub use ids::{
    ChannelId, FirmwareId, PlaySessionId, SaveId, SnapshotId, StateId, SyncSessionId, TokenId,
    UserId,
};
pub use library::{
    Collection, Firmware, NewCollection, Platform, ProviderIds, Rom, RomDetail, RomFetcher,
    RomFile, RomFilter, RomIdIndex, RomMetadatum, RomPage, RomUser, RomUserPatch, RomUserStatus,
    SiblingRom, SortDir,
};
pub use play::{ActivityEntry, PlaySession, PlaySessionEntry, PlaySessionIngest, PlaySessionQuery};
pub use saves::{
    ClientSave, DeviceSync, NegotiateRequest, NegotiateResponse, Save, SaveDownloadOptions,
    SaveQuery, SaveUpload, State, StateQuery, StateUpload, SyncAction, SyncComplete,
    SyncCompleteResponse, SyncOperation, SyncSession, SyncSessionStatus,
};
pub use server::ServerUrl;
pub use snapshots::{
    Channel, ChannelQuery, ConflictReason, HistoryQuery, ManifestSave, PushOutcome, SaveFormat,
    SaveShape, Snapshot, SnapshotKind, SnapshotManifest, SnapshotPush,
};
pub use tls::{
    CertFingerprint, ServerCertificate, TrustPolicy, fetch_certificate, install_crypto_provider,
};
pub use upload::{UploadFile, UploadSource};

/// Re-exported so callers can name the chunk type of a [`Download`] stream.
pub use bytes::Bytes;
