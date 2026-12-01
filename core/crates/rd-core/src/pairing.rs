//! Pairing and authentication (design 02 §2.3): check the server, the device
//! authorization flow (primary), a pasted client token (fallback), and
//! sign-out.
//!
//! Pairing persists the `server` row (addresses, version, capabilities, user,
//! device id, this install's UUID, the token's keystore key) and the token in
//! the OS keystore, then replaces the core's [`Account`].

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rd_model::{DeviceId, ServerId};
use rd_romm::{
    ApiToken, DeviceAuthRequest, DeviceAuthorization, DevicePoll, DeviceRegistration, RommClient,
    RommError, ServerInfo, ServerUrl,
};

use crate::account::Account;
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, NoticeLevel};
use crate::server_record::{self, ServerRecord};
use crate::views::{PairPoll, PairingCode, ServerCheck};
use crate::{Shared, background};

/// A device pairing in progress.
pub struct Pairing {
    /// Tells this pairing from a later one (a new code), so a poll that
    /// was answered after a cancel or a new code is dropped.
    id: u64,
    client: RommClient,
    info: ServerInfo,
    auth: DeviceAuthorization,
    interval: Duration,
    next_poll: Instant,
}

/// The first candidate address that answers like RomM. Without a scheme,
/// `https://` is tried first; plain `http://` only when nothing answers on
/// HTTPS (a TLS problem is reported, never silently downgraded).
async fn resolve_server(s: &Shared, input: &str) -> Result<(ServerInfo, RommClient)> {
    let mut last: Option<RommError> = None;
    for url in ServerUrl::candidates(input)? {
        let client = RommClient::new(url, s.client_config.clone())?;
        match client.heartbeat().await {
            Ok(info) => return Ok((info, client)),
            Err(e @ RommError::Tls { .. }) => return Err(e.into()),
            Err(e) => last = Some(e),
        }
    }
    Err(last
        .map(CoreError::from)
        .unwrap_or_else(|| CoreError::Invalid("no server address".into())))
}

fn unsupported_message(info: &ServerInfo) -> Option<String> {
    (!info.is_supported()).then(|| {
        format!(
            "RomM {} or newer is required; this server runs {}",
            rd_romm::MINIMUM_VERSION,
            info.version_string
        )
    })
}

pub async fn check_server(s: &Shared, input: &str) -> Result<ServerCheck> {
    let (info, client) = resolve_server(s, input).await?;
    Ok(ServerCheck {
        url: client.server().to_string(),
        version: info.version_string.clone(),
        supported: info.is_supported(),
        save_sync_v2: info.save_sync_v2,
        message: unsupported_message(&info),
    })
}

pub async fn start(s: &Shared, input: &str) -> Result<PairingCode> {
    let (info, client) = resolve_server(s, input).await?;
    info.ensure_supported()?;
    let request = DeviceAuthRequest::new(s.install_id.clone(), s.device_name());
    let auth = client.start_device_authorization(&request).await?;
    let code = PairingCode {
        user_code: auth.user_code.clone(),
        verification_url: auth.verification_url_complete(client.server()).to_string(),
        expires_in_secs: auth.expires_in.as_secs() as u32,
        interval_secs: auth.interval.as_secs() as u32,
    };
    let interval = auth.interval.max(Duration::from_secs(1));
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    *s.pairing.lock().await = Some(Pairing {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        client,
        info,
        auth,
        interval,
        next_poll: Instant::now(),
    });
    Ok(code)
}

/// Poll the pairing once (honouring the server's interval). The lock is
/// not held while the request runs, so [`cancel`] never waits for the
/// network; an answer that arrives after a cancel (or after a new code was
/// asked for) is dropped and reported as [`PairPoll::Cancelled`].
pub async fn poll(s: &Arc<Shared>) -> Result<PairPoll> {
    let (id, client, auth) = {
        let mut guard = s.pairing.lock().await;
        let Some(p) = guard.as_mut() else {
            return Err(CoreError::NoPairing);
        };
        if p.auth.is_expired() {
            *guard = None;
            return Ok(PairPoll::Expired);
        }
        let now = Instant::now();
        if now < p.next_poll {
            return Ok(PairPoll::Pending);
        }
        p.next_poll = now + p.interval;
        (p.id, p.client.clone(), p.auth.clone())
    };
    let answer = client.poll_device_token(&auth).await;
    let mut guard = s.pairing.lock().await;
    let Some(p) = guard.as_mut().filter(|p| p.id == id) else {
        tracing::info!("pairing cancelled while a poll was answered; ignoring the answer");
        return Ok(PairPoll::Cancelled);
    };
    let now = Instant::now();
    match answer {
        Ok(DevicePoll::Pending) => Ok(PairPoll::Pending),
        Ok(DevicePoll::SlowDown) => {
            p.interval += Duration::from_secs(5);
            p.next_poll = now + p.interval;
            Ok(PairPoll::Pending)
        }
        Ok(DevicePoll::Denied) => {
            *guard = None;
            Ok(PairPoll::Denied)
        }
        Ok(DevicePoll::Expired) => {
            *guard = None;
            Ok(PairPoll::Expired)
        }
        Ok(DevicePoll::Approved(token)) => {
            let Some(p) = guard.take() else {
                return Err(CoreError::NoPairing);
            };
            drop(guard);
            match finish(s, p.client, p.info, token.token, Some(token.device_id)).await {
                Ok(username) => Ok(PairPoll::Approved { username }),
                Err(e) => Ok(PairPoll::Failed {
                    message: e.to_string(),
                }),
            }
        }
        // Network trouble or rate limiting: keep polling.
        Err(e) if e.is_retryable() => Ok(PairPoll::Pending),
        Err(e) => {
            *guard = None;
            Ok(PairPoll::Failed {
                message: e.to_string(),
            })
        }
    }
}

/// Stop the pairing in progress ("Cancel" on the code screen): polling
/// stops, and an answer already on its way is dropped. True when there was
/// one to stop. The server's code simply expires.
pub async fn cancel(s: &Shared) -> bool {
    let stopped = s.pairing.lock().await.take().is_some();
    if stopped {
        tracing::info!("pairing cancelled");
    }
    stopped
}

pub async fn with_token(s: &Arc<Shared>, input: &str, token: &str) -> Result<String> {
    let (info, client) = resolve_server(s, input).await?;
    info.ensure_supported()?;
    let token = ApiToken::new(token)?;
    finish(s, client, info, token, None).await
}

/// Validate the token, make sure the device is registered, persist the
/// server and the token, and connect. Returns the username.
async fn finish(
    s: &Arc<Shared>,
    client: RommClient,
    info: ServerInfo,
    token: ApiToken,
    device_id: Option<DeviceId>,
) -> Result<String> {
    client.set_token(Some(token.clone()));
    let user = client.current_user().await?;
    let device_id = match device_id.or_else(|| user.device_id()) {
        Some(d) => d,
        // A pasted token is not bound to a device: register this one. The
        // hostname is derived from the install id, so pairing again finds
        // the same device instead of adding one.
        None => {
            let registration =
                DeviceRegistration::new(s.device_name(), format!("rommdeck-{}", s.install_id));
            client.register_device(&registration).await?.device_id
        }
    };
    let url = client.server().to_string();
    let existing = s.with_db(|c| server_record::find_by_url(c, &url))?;
    let mut record = existing.unwrap_or_else(|| ServerRecord {
        id: ServerId(0),
        name: String::new(),
        base_urls: Vec::new(),
        version: None,
        capabilities: serde_json::Value::Null,
        user_id: None,
        username: None,
        device_id: None,
        client_device_identifier: s.install_id.clone(),
        token_ref: None,
        paired_at: None,
        last_refresh_at: None,
        last_full_sync_at: None,
    });
    record.name = client.server().host().to_owned();
    record.base_urls.retain(|u| u.trim_end_matches('/') != url);
    record.base_urls.insert(0, url);
    record.version = Some(info.version_string.clone());
    record.capabilities = info.raw.clone();
    record.user_id = Some(user.id.0);
    record.username = Some(user.username.clone());
    record.device_id = Some(device_id.0.clone());
    record.client_device_identifier = s.install_id.clone();
    record.paired_at = Some(server_record::now());
    record.token_ref = None;
    record.id = s.with_db(|c| server_record::save(c, &record))?;
    let key = ServerRecord::token_key(record.id);
    match s.creds.set(&key, token.expose()) {
        Ok(()) => record.token_ref = Some(key),
        Err(e) => {
            tracing::warn!(error = %e, "could not store the RomM token in the OS keystore");
            s.events.notice(
                NoticeLevel::Warning,
                "RommDeck could not save your sign-in in the system keystore; you will need to pair again after restarting",
            );
        }
    }
    s.with_db(|c| server_record::save(c, &record))?;
    let account = Arc::new(Account::new(s, record, client)?);
    // Signed in somewhere else before: that pairing is replaced.
    if let Some(old) = s.account()
        && old.server_id != account.server_id
    {
        tracing::info!("replacing the previous server");
    }
    s.set_account(Some(account));
    s.set_online(true);
    s.events.emit(CoreEvent::StatusChanged);
    background::after_connect(s);
    tracing::info!(host = %s.account().map(|a| a.record().name).unwrap_or_default(), "paired");
    Ok(user.username)
}

pub async fn sign_out(s: &Shared) -> Result<()> {
    *s.pairing.lock().await = None;
    if let Some(account) = s.account() {
        if let Some(key) = account.record().token_ref
            && let Err(e) = s.creds.delete(&key)
        {
            tracing::warn!(error = %e, "could not delete the RomM token from the keystore");
        }
        s.with_db(|c| server_record::clear_token(c, account.server_id))?;
    }
    s.set_account(None);
    s.set_online(false);
    s.events.emit(CoreEvent::StatusChanged);
    Ok(())
}
