//! Pairing and authentication (design 02 §2.3).
//!
//! The primary sign-in is RomM's device authorization flow: RommDeck shows a
//! code and QR, the user approves it in a browser that is already signed in,
//! and RomM hands back a device-bound `rmm_…` token. Fallbacks are a pasted
//! client token, or an 8-character pair code exchanged for a token. Those two
//! give tokens that are not bound to a device, so RommDeck registers its
//! device itself with [`RommClient::register_device`].

use std::fmt;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use rd_model::DeviceId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

use crate::client::RommClient;
use crate::error::{Result, RommError, detail_of};
use crate::ids::{TokenId, UserId};
use crate::server::ServerUrl;

/// The scopes RommDeck asks for when pairing (design 02 §2.3).
pub const DEFAULT_SCOPES: &[&str] = &[
    "me.read",
    "me.write",
    "roms.read",
    "roms.user.read",
    "roms.user.write",
    "platforms.read",
    "firmware.read",
    "assets.read",
    "assets.write",
    "devices.read",
    "devices.write",
    "collections.read",
    "collections.write",
];

/// A RomM API token (`rmm_…` client token, or an OAuth access token).
///
/// `Debug` never shows the secret and there is no `Display`. Use
/// [`ApiToken::expose`] only to hand it to the OS keystore.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiToken(String);

impl ApiToken {
    /// Wrap a token, trimming whitespace (pasted tokens often carry some).
    pub fn new(token: impl Into<String>) -> Result<Self> {
        let token = token.into().trim().to_owned();
        if token.is_empty() || token.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(RommError::InvalidInput(
                "the token is empty or contains spaces".into(),
            ));
        }
        Ok(Self(token))
    }

    /// The secret itself.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// True for a RomM client token (`rmm_` prefix).
    pub fn is_client_token(&self) -> bool {
        self.0.starts_with("rmm_")
    }
}

impl fmt::Debug for ApiToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiToken(***)")
    }
}

/// The secret a device polls with during the device flow. Never logged.
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCode(String);

impl DeviceCode {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceCode(***)")
    }
}

/// What `POST /api/auth/device/init` needs.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceAuthRequest {
    /// A random UUID generated once per install. RomM de-duplicates devices
    /// on it, so pairing again does not create a second device.
    pub client_device_identifier: String,
    /// The device name shown in RomM, for example "AYN Thor".
    pub name: String,
    /// The client name, for example "RommDeck".
    pub client: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_version: Option<String>,
    pub requested_scopes: Vec<String>,
}

impl DeviceAuthRequest {
    /// A request with RommDeck's client name, this OS as the platform, this
    /// crate's version and [`DEFAULT_SCOPES`].
    pub fn new(client_device_identifier: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            client_device_identifier: client_device_identifier.into(),
            name: name.into(),
            client: "RommDeck".into(),
            platform: Some(std::env::consts::OS.into()),
            client_version: Some(env!("CARGO_PKG_VERSION").into()),
            requested_scopes: DEFAULT_SCOPES.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

/// A started device authorization: show `user_code` and a QR code of
/// [`DeviceAuthorization::verification_url_complete`], then poll.
#[derive(Debug, Clone)]
pub struct DeviceAuthorization {
    pub device_code: DeviceCode,
    /// The short code the user approves, for example `ABCD2345`.
    pub user_code: String,
    /// Relative web-UI path, `/pair/device`.
    pub verification_path: String,
    /// The same path with `?user_code=…`, for the QR code.
    pub verification_path_complete: String,
    /// How long the codes stay valid (10 minutes on RomM).
    pub expires_in: Duration,
    /// How often to poll.
    pub interval: Duration,
    /// When the codes were issued (local monotonic clock).
    pub issued_at: Instant,
}

impl DeviceAuthorization {
    /// Where the user approves: `<server>/pair/device`.
    pub fn verification_url(&self, server: &ServerUrl) -> Url {
        server.resolve_path(&self.verification_path)
    }

    /// The approval page with the code filled in, for the QR code.
    pub fn verification_url_complete(&self, server: &ServerUrl) -> Url {
        server.resolve_path(&self.verification_path_complete)
    }

    /// When the codes stop working.
    pub fn deadline(&self) -> Instant {
        self.issued_at + self.expires_in
    }

    /// True once the codes have expired.
    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.deadline()
    }
}

#[derive(Deserialize)]
struct DeviceAuthInitResponse {
    device_code: String,
    user_code: String,
    #[serde(default)]
    verification_path: Option<String>,
    #[serde(default)]
    verification_path_complete: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    expires_in: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    interval: Option<i64>,
}

/// The token a device receives once its pairing is approved.
#[derive(Debug, Clone)]
pub struct DeviceToken {
    pub token: ApiToken,
    /// The token row's id (5.5+; 5.4.1 does not send it).
    pub token_id: Option<TokenId>,
    /// The device RomM created or updated for this install.
    pub device_id: DeviceId,
    pub scopes: Vec<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct DeviceTokenResponse {
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    id: Option<i64>,
    access_token: String,
    device_id: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    scopes: Vec<String>,
    #[serde(default, with = "crate::time::opt")]
    expires_at: Option<DateTime<Utc>>,
}

/// The answer to one poll of `POST /api/auth/device/token`.
#[derive(Debug, Clone)]
pub enum DevicePoll {
    /// The user has not answered yet; poll again after the interval.
    Pending,
    /// Polled too fast; add 5 seconds to the interval.
    SlowDown,
    /// Approved: here is the token.
    Approved(DeviceToken),
    /// The user denied the request.
    Denied,
    /// The code expired or was already used; start again.
    Expired,
}

/// Tuning for [`RommClient::wait_for_device_token_with`].
#[derive(Debug, Clone)]
pub struct DevicePollOptions {
    /// Added to the interval on every `slow_down` (RFC 8628 says 5 s).
    pub slow_down_step: Duration,
    /// The shortest interval used, whatever the server says.
    pub min_interval: Duration,
}

impl Default for DevicePollOptions {
    fn default() -> Self {
        Self {
            slow_down_step: Duration::from_secs(5),
            min_interval: Duration::from_secs(1),
        }
    }
}

/// Tokens from the OAuth2 password grant (`POST /api/token`).
///
/// The access token lasts 30 minutes. Refresh tokens are single use and
/// rotate, so callers must serialise refreshes behind one lock; prefer the
/// long-lived device token where possible.
#[derive(Debug, Clone)]
pub struct OAuthTokens {
    pub access_token: ApiToken,
    pub refresh_token: Option<ApiToken>,
    pub expires_in: Duration,
    pub refresh_expires_in: Option<Duration>,
}

#[derive(Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    expires: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    refresh_expires: Option<i64>,
}

impl OAuthTokenResponse {
    fn into_tokens(self) -> Result<OAuthTokens> {
        Ok(OAuthTokens {
            access_token: ApiToken::new(self.access_token)?,
            refresh_token: self.refresh_token.map(ApiToken::new).transpose()?,
            expires_in: Duration::from_secs(self.expires.unwrap_or(1800).max(0) as u64),
            refresh_expires_in: self
                .refresh_expires
                .map(|s| Duration::from_secs(s.max(0) as u64)),
        })
    }
}

/// A token obtained by exchanging a pair code (not device-bound).
#[derive(Debug, Clone)]
pub struct ExchangedToken {
    pub token: ApiToken,
    pub token_id: TokenId,
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub user_id: Option<UserId>,
    /// Set only if the token is bound to a device (pair-code tokens are not).
    pub device_id: Option<DeviceId>,
}

#[derive(Deserialize)]
struct ClientTokenCreateResponse {
    id: i64,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    name: String,
    #[serde(default, deserialize_with = "crate::de::nullable")]
    scopes: Vec<String>,
    #[serde(default, with = "crate::time::opt")]
    expires_at: Option<DateTime<Utc>>,
    #[serde(default, deserialize_with = "crate::de::lenient_i64")]
    user_id: Option<i64>,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    device_id: Option<String>,
    raw_token: String,
}

/// The signed-in user (`GET /api/users/me`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct User {
    pub id: UserId,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub username: String,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub email: Option<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub enabled: bool,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub role: String,
    /// The user's scopes (a token may hold fewer).
    #[serde(deserialize_with = "crate::de::nullable")]
    pub oauth_scopes: Vec<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub avatar_path: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub ra_username: Option<String>,
    /// The device the token is bound to, when it is device-bound.
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub current_device_id: Option<String>,
    /// Free-form settings shared with RomM's web UI (replaced whole on write).
    pub ui_settings: Option<Value>,
    #[serde(with = "crate::time::opt")]
    pub last_active: Option<DateTime<Utc>>,
    #[serde(with = "crate::time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::time::opt")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl User {
    /// The bound device, if the token is device-bound.
    pub fn device_id(&self) -> Option<DeviceId> {
        self.current_device_id.clone().map(DeviceId)
    }

    /// True for RomM admins (who bypass every scope check).
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
}

/// `POST /api/devices` for tokens that are not device-bound.
///
/// RomM returns an existing device instead of creating a new one when the MAC
/// address, or the hostname together with the platform, match one it has.
/// Send a stable `hostname` so registering again is idempotent.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DeviceRegistration {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mac_address: Option<String>,
    /// `api` for RommDeck.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_mode: Option<String>,
    /// Device flags such as `{"remote_install": true}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<std::collections::BTreeMap<String, bool>>,
    /// Return the existing device on a fingerprint match (default true).
    pub allow_existing: bool,
    /// Always create a new device.
    pub allow_duplicate: bool,
}

impl DeviceRegistration {
    /// RommDeck's registration: client name and version, this OS, API sync.
    pub fn new(name: impl Into<String>, hostname: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            platform: Some(std::env::consts::OS.into()),
            client: Some("RommDeck".into()),
            client_version: Some(env!("CARGO_PKG_VERSION").into()),
            hostname: Some(hostname.into()),
            mac_address: None,
            sync_mode: Some("api".into()),
            capabilities: None,
            allow_existing: true,
            allow_duplicate: false,
        }
    }
}

/// A registered device.
#[derive(Debug, Clone, Deserialize)]
pub struct RegisteredDevice {
    pub device_id: DeviceId,
    #[serde(default, deserialize_with = "crate::de::lenient_string")]
    pub name: Option<String>,
    #[serde(default, with = "crate::time::opt")]
    pub created_at: Option<DateTime<Utc>>,
    /// True when RomM returned an existing device (HTTP 200, not 201).
    #[serde(skip)]
    pub existing: bool,
}

/// A device as `GET /api/devices` lists it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Device {
    pub id: String,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub name: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub platform: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub client: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub client_version: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub hostname: Option<String>,
    #[serde(deserialize_with = "crate::de::lenient_string")]
    pub client_device_identifier: Option<String>,
    #[serde(deserialize_with = "crate::de::nullable")]
    pub sync_enabled: bool,
    #[serde(with = "crate::time::opt")]
    pub last_seen: Option<DateTime<Utc>>,
}

impl RommClient {
    /// Start the device flow: `POST /api/auth/device/init` (no token needed).
    /// RomM allows 10 of these per minute per IP.
    pub async fn start_device_authorization(
        &self,
        request: &DeviceAuthRequest,
    ) -> Result<DeviceAuthorization> {
        let rb = self
            .post(self.api(&["auth", "device", "init"]))
            .json(request);
        let resp: DeviceAuthInitResponse = self.call_json(rb, "device authorization").await?;
        let verification_path = resp
            .verification_path
            .unwrap_or_else(|| "/pair/device".into());
        let verification_path_complete = resp
            .verification_path_complete
            .unwrap_or_else(|| format!("{verification_path}?user_code={}", resp.user_code));
        Ok(DeviceAuthorization {
            device_code: DeviceCode(resp.device_code),
            user_code: resp.user_code,
            verification_path,
            verification_path_complete,
            expires_in: Duration::from_secs(resp.expires_in.unwrap_or(600).max(0) as u64),
            interval: Duration::from_secs(resp.interval.unwrap_or(5).max(0) as u64),
            issued_at: Instant::now(),
        })
    }

    /// Poll `POST /api/auth/device/token` once. Pending, slow-down, denied
    /// and expired answers (HTTP 400 with an RFC 8628 `detail`) come back as
    /// [`DevicePoll`] values, not errors.
    pub async fn poll_device_token(
        &self,
        authorization: &DeviceAuthorization,
    ) -> Result<DevicePoll> {
        let rb = self
            .post(self.api(&["auth", "device", "token"]))
            .json(&json!({ "device_code": authorization.device_code.expose() }));
        let raw = self.call_raw(rb).await?;
        if raw.status.as_u16() == 400 {
            let detail = raw
                .json_value()
                .as_ref()
                .and_then(detail_of)
                .unwrap_or_default();
            return match detail.as_str() {
                "authorization_pending" => Ok(DevicePoll::Pending),
                "slow_down" => Ok(DevicePoll::SlowDown),
                "access_denied" => Ok(DevicePoll::Denied),
                "expired_token" => Ok(DevicePoll::Expired),
                _ => Err(raw.error()),
            };
        }
        let resp: DeviceTokenResponse = raw.into_json("device token")?;
        Ok(DevicePoll::Approved(DeviceToken {
            token: ApiToken::new(resp.access_token)?,
            token_id: resp.id.map(TokenId),
            device_id: DeviceId(resp.device_id),
            scopes: resp.scopes,
            expires_at: resp.expires_at,
        }))
    }

    /// Poll until the user approves, honouring `interval` and `slow_down`,
    /// with the default [`DevicePollOptions`]. See
    /// [`RommClient::wait_for_device_token_with`].
    pub async fn wait_for_device_token(
        &self,
        authorization: &DeviceAuthorization,
    ) -> Result<DeviceToken> {
        self.wait_for_device_token_with(authorization, &DevicePollOptions::default())
            .await
    }

    /// Poll until the user approves. Returns [`RommError::AccessDenied`] if
    /// they deny it and [`RommError::ExpiredToken`] when the code expires.
    /// Network trouble and rate limiting are retried until the code expires.
    /// Dropping the future cancels the wait.
    pub async fn wait_for_device_token_with(
        &self,
        authorization: &DeviceAuthorization,
        options: &DevicePollOptions,
    ) -> Result<DeviceToken> {
        let mut interval = authorization.interval.max(options.min_interval);
        let deadline = authorization.deadline();
        loop {
            if Instant::now() >= deadline {
                return Err(RommError::ExpiredToken);
            }
            let mut wait = interval;
            match self.poll_device_token(authorization).await {
                Ok(DevicePoll::Approved(token)) => return Ok(token),
                Ok(DevicePoll::Pending) => {}
                Ok(DevicePoll::SlowDown) => {
                    interval += options.slow_down_step;
                    wait = interval;
                }
                Ok(DevicePoll::Denied) => return Err(RommError::AccessDenied),
                Ok(DevicePoll::Expired) => return Err(RommError::ExpiredToken),
                Err(RommError::RateLimited { retry_after }) => {
                    wait = retry_after.unwrap_or(interval * 2).max(interval);
                }
                Err(e) if e.is_retryable() => {
                    tracing::debug!(error = %e, "device token poll failed; retrying");
                    wait = interval * 2;
                }
                Err(e) => return Err(e),
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(RommError::ExpiredToken);
            }
            tokio::time::sleep(wait.min(deadline - now)).await;
        }
    }

    /// Exchange an 8-character pair code for a token:
    /// `POST /api/client-tokens/exchange` (no token needed). The code is
    /// valid for 60 seconds and RomM allows 5 attempts per minute per IP. The
    /// token is not device-bound: register the device afterwards.
    pub async fn exchange_pair_code(&self, code: &str) -> Result<ExchangedToken> {
        let normalised: String = code
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if normalised.is_empty() {
            return Err(RommError::InvalidInput("empty pair code".into()));
        }
        let rb = self
            .post(self.api(&["client-tokens", "exchange"]))
            .json(&json!({ "code": normalised }));
        let resp: ClientTokenCreateResponse = self.call_json(rb, "token exchange").await?;
        Ok(ExchangedToken {
            token: ApiToken::new(resp.raw_token)?,
            token_id: TokenId(resp.id),
            name: resp.name,
            scopes: resp.scopes,
            expires_at: resp.expires_at,
            user_id: resp.user_id.map(UserId),
            device_id: resp.device_id.map(DeviceId),
        })
    }

    /// `GET /api/users/me`: who the token belongs to. Use it to validate a
    /// pasted token (a bad one gives [`RommError::Unauthorized`]).
    pub async fn current_user(&self) -> Result<User> {
        let rb = self.get(self.api(&["users", "me"]));
        let user: Option<User> = self.call_json(rb, "current user").await?;
        user.ok_or(RommError::Unauthorized)
    }

    /// `POST /api/devices`: register this device (for tokens that are not
    /// device-bound). Idempotent by fingerprint; see [`DeviceRegistration`].
    pub async fn register_device(
        &self,
        registration: &DeviceRegistration,
    ) -> Result<RegisteredDevice> {
        let rb = self.post(self.api(&["devices"])).json(registration);
        let raw = self.call_raw(rb).await?;
        let existing = raw.status.as_u16() == 200;
        let mut device: RegisteredDevice = raw.into_json("device registration")?;
        device.existing = existing;
        Ok(device)
    }

    /// `GET /api/devices`: the user's devices (a device-bound token sees only its own).
    pub async fn devices(&self) -> Result<Vec<Device>> {
        let rb = self.get(self.api(&["devices"]));
        self.call_json(rb, "devices").await
    }

    /// `PUT /api/devices/{id}` with `{name}`: rename a device (RomM 5.4+,
    /// `devices.write`; a device-bound token may rename its own device).
    /// Returns the device as the server now has it.
    pub async fn rename_device(&self, device_id: &DeviceId, name: &str) -> Result<Device> {
        #[derive(Serialize)]
        struct Rename<'a> {
            name: &'a str,
        }
        let rb = self
            .put(self.api(&["devices", &device_id.0]))
            .json(&Rename { name });
        self.call_json(rb, "device").await
    }

    /// The OAuth2 password grant (`POST /api/token`), the last sign-in
    /// fallback (design 02 §2.3). RomM refuses the whole grant with 403 if
    /// any requested scope is outside the user's allowance. The heartbeat's
    /// `password_login_disabled` is only a UI hint; the server does not
    /// enforce it here.
    pub async fn password_grant(
        &self,
        username: &str,
        password: &str,
        scopes: &[&str],
    ) -> Result<OAuthTokens> {
        let form = [
            ("grant_type", "password".to_owned()),
            ("username", username.to_owned()),
            ("password", password.to_owned()),
            ("scope", scopes.join(" ")),
        ];
        let rb = self.post(self.api(&["token"])).form(&form);
        let resp: OAuthTokenResponse = self.call_json(rb, "oauth token").await?;
        resp.into_tokens()
    }

    /// Exchange a refresh token for new tokens. The old refresh token stops
    /// working (single use): never run two refreshes at once.
    pub async fn refresh_grant(&self, refresh_token: &ApiToken) -> Result<OAuthTokens> {
        let form = [
            ("grant_type", "refresh_token".to_owned()),
            ("refresh_token", refresh_token.expose().to_owned()),
        ];
        let rb = self.post(self.api(&["token"])).form(&form);
        let resp: OAuthTokenResponse = self.call_json(rb, "oauth token").await?;
        resp.into_tokens()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_never_print() {
        let t = ApiToken::new("  rmm_abcdef  ").unwrap();
        assert_eq!(t.expose(), "rmm_abcdef");
        assert!(t.is_client_token());
        assert_eq!(format!("{t:?}"), "ApiToken(***)");
        assert!(ApiToken::new("a b").is_err());
        assert!(ApiToken::new("").is_err());
        let code = DeviceCode("secret".into());
        assert_eq!(format!("{code:?}"), "DeviceCode(***)");
    }

    #[test]
    fn builds_verification_urls() {
        let server = ServerUrl::parse("http://romm.local:8080").unwrap();
        let auth = DeviceAuthorization {
            device_code: DeviceCode("x".into()),
            user_code: "ABCD2345".into(),
            verification_path: "/pair/device".into(),
            verification_path_complete: "/pair/device?user_code=ABCD2345".into(),
            expires_in: Duration::from_secs(600),
            interval: Duration::from_secs(5),
            issued_at: Instant::now(),
        };
        assert_eq!(
            auth.verification_url(&server).as_str(),
            "http://romm.local:8080/pair/device"
        );
        assert_eq!(
            auth.verification_url_complete(&server).as_str(),
            "http://romm.local:8080/pair/device?user_code=ABCD2345"
        );
    }
}
