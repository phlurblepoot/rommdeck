//! The client object, its configuration and the request plumbing every
//! endpoint module uses.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use bytes::Bytes;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use tokio::sync::Semaphore;
use url::Url;

use crate::auth::ApiToken;
use crate::capabilities::ServerInfo;
use crate::error::{Result, RommError};
use crate::server::ServerUrl;
use crate::tls::{TrustPolicy, install_crypto_provider, pinned_config};

/// How a [`RommClient`] behaves. `Default` gives RommDeck's settings.
#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// Sent in `User-Agent` as `<name>/<version>`.
    pub client_name: String,
    /// Sent in `User-Agent` as `<name>/<version>`.
    pub client_version: String,
    /// How the server's certificate is checked.
    pub trust: TrustPolicy,
    /// Time allowed to open a connection.
    pub connect_timeout: Duration,
    /// Total time allowed for one JSON API call.
    pub request_timeout: Duration,
    /// Total time allowed for the heartbeat (kept short: it is the
    /// "is the server reachable" probe).
    pub heartbeat_timeout: Duration,
    /// Longest silence while reading a response (download streams included).
    pub read_timeout: Duration,
    /// JSON API calls in flight at once. Content downloads are not counted:
    /// the download queue limits those itself.
    pub max_concurrent_requests: usize,
    /// Assumed slowest upload speed, used to size upload timeouts.
    pub min_upload_bytes_per_sec: u64,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            client_name: "RommDeck".into(),
            client_version: env!("CARGO_PKG_VERSION").into(),
            trust: TrustPolicy::Platform,
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(60),
            heartbeat_timeout: Duration::from_secs(15),
            read_timeout: Duration::from_secs(60),
            max_concurrent_requests: 4,
            min_upload_bytes_per_sec: 128 * 1024,
        }
    }
}

/// A typed async client for one RomM server (5.4 and 5.5).
///
/// Cheap to clone; clones share the connection pool, the token, the cached
/// [`ServerInfo`] and the limit on concurrent API calls.
#[derive(Clone)]
pub struct RommClient {
    inner: Arc<Inner>,
}

struct Inner {
    http: reqwest::Client,
    server: ServerUrl,
    config: ClientConfig,
    token: RwLock<Option<ApiToken>>,
    info: RwLock<Option<ServerInfo>>,
    permits: Semaphore,
}

impl std::fmt::Debug for RommClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The host only: full server addresses stay out of logs.
        f.debug_struct("RommClient")
            .field("host", &self.inner.server.host())
            .field("has_token", &self.has_token())
            .finish()
    }
}

impl RommClient {
    /// A client for `server`. Installs the `ring` crypto provider if needed.
    pub fn new(server: ServerUrl, config: ClientConfig) -> Result<Self> {
        install_crypto_provider();
        let user_agent = format!(
            "{}/{} ({})",
            config.client_name,
            config.client_version,
            std::env::consts::OS
        );
        let mut builder = reqwest::Client::builder()
            .user_agent(user_agent)
            .connect_timeout(config.connect_timeout)
            .read_timeout(config.read_timeout)
            .pool_idle_timeout(Duration::from_secs(90));
        if let TrustPolicy::Pinned(pin) = &config.trust {
            builder = builder.tls_backend_preconfigured(pinned_config(*pin)?);
        }
        let http = builder.build().map_err(RommError::from_reqwest)?;
        let permits = Semaphore::new(config.max_concurrent_requests.max(1));
        Ok(Self {
            inner: Arc::new(Inner {
                http,
                server,
                config,
                token: RwLock::new(None),
                info: RwLock::new(None),
                permits,
            }),
        })
    }

    /// A client for `server` that authenticates with `token`.
    pub fn with_token(server: ServerUrl, config: ClientConfig, token: ApiToken) -> Result<Self> {
        let client = Self::new(server, config)?;
        client.set_token(Some(token));
        Ok(client)
    }

    /// The server this client talks to.
    pub fn server(&self) -> &ServerUrl {
        &self.inner.server
    }

    /// The configuration the client was built with.
    pub fn config(&self) -> &ClientConfig {
        &self.inner.config
    }

    /// Set or clear the bearer token used for every call.
    pub fn set_token(&self, token: Option<ApiToken>) {
        if let Ok(mut slot) = self.inner.token.write() {
            *slot = token;
        }
    }

    /// True when a token is set.
    pub fn has_token(&self) -> bool {
        self.inner.token.read().is_ok_and(|t| t.is_some())
    }

    /// The server info from the last successful heartbeat, if any.
    pub fn cached_server_info(&self) -> Option<ServerInfo> {
        self.inner.info.read().ok().and_then(|i| i.clone())
    }

    /// Replace the cached server info (for example one restored from the
    /// database, so the first call does not need a heartbeat).
    pub fn set_server_info(&self, info: ServerInfo) {
        if let Ok(mut slot) = self.inner.info.write() {
            *slot = Some(info);
        }
    }

    // ---- request plumbing (crate-internal) -------------------------------

    pub(crate) fn api(&self, segments: &[&str]) -> Url {
        self.inner.server.api(segments)
    }

    pub(crate) fn request(&self, method: Method, url: Url) -> RequestBuilder {
        tracing::debug!(%method, path = url.path(), "romm request");
        let rb = self.inner.http.request(method, url);
        match self.inner.token.read().ok().and_then(|t| t.clone()) {
            Some(token) => rb.bearer_auth(token.expose()),
            None => rb,
        }
    }

    pub(crate) fn get(&self, url: Url) -> RequestBuilder {
        self.request(Method::GET, url)
            .timeout(self.inner.config.request_timeout)
    }

    pub(crate) fn post(&self, url: Url) -> RequestBuilder {
        self.request(Method::POST, url)
            .timeout(self.inner.config.request_timeout)
    }

    pub(crate) fn put(&self, url: Url) -> RequestBuilder {
        self.request(Method::PUT, url)
            .timeout(self.inner.config.request_timeout)
    }

    pub(crate) fn delete(&self, url: Url) -> RequestBuilder {
        self.request(Method::DELETE, url)
            .timeout(self.inner.config.request_timeout)
    }

    /// A timeout for an upload of `bytes`: the API timeout plus the time the
    /// slowest expected link needs.
    pub(crate) fn upload_timeout(&self, bytes: u64) -> Duration {
        let cfg = &self.inner.config;
        cfg.request_timeout + Duration::from_secs(bytes / cfg.min_upload_bytes_per_sec.max(1))
    }

    /// Send under the API concurrency limit and read the whole body. Returns
    /// the status, headers and body whatever the status is.
    pub(crate) async fn call_raw(&self, rb: RequestBuilder) -> Result<RawResponse> {
        let _permit = self
            .inner
            .permits
            .acquire()
            .await
            .map_err(|_| RommError::InvalidInput("client is shutting down".into()))?;
        let resp = rb.send().await.map_err(RommError::from_reqwest)?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp.bytes().await.map_err(RommError::from_reqwest)?;
        Ok(RawResponse {
            status,
            headers,
            body,
        })
    }

    /// Send, map error statuses, and decode a JSON body.
    pub(crate) async fn call_json<T: DeserializeOwned>(
        &self,
        rb: RequestBuilder,
        what: &str,
    ) -> Result<T> {
        self.call_raw(rb).await?.into_json(what)
    }

    /// Send and map error statuses, ignoring any body (204 and friends).
    pub(crate) async fn call_empty(&self, rb: RequestBuilder) -> Result<()> {
        self.call_raw(rb).await?.ok().map(|_| ())
    }

    /// Send without the API concurrency limit and return the streaming
    /// response. Error statuses are mapped (their small bodies are read).
    pub(crate) async fn send_streaming(&self, rb: RequestBuilder) -> Result<Response> {
        let resp = rb.send().await.map_err(RommError::from_reqwest)?;
        let status = resp.status();
        if status.is_success() || status == StatusCode::RANGE_NOT_SATISFIABLE {
            return Ok(resp);
        }
        let retry_after = retry_after(resp.headers());
        let body = resp.bytes().await.unwrap_or_default();
        Err(RommError::from_status(status, &body, retry_after))
    }
}

/// A fully read response.
#[derive(Debug)]
pub(crate) struct RawResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl RawResponse {
    /// The response if its status is a success, else the mapped error.
    pub fn ok(self) -> Result<Self> {
        if self.status.is_success() {
            Ok(self)
        } else {
            Err(self.error())
        }
    }

    pub fn error(&self) -> RommError {
        RommError::from_status(self.status, &self.body, retry_after(&self.headers))
    }

    pub fn into_json<T: DeserializeOwned>(self, what: &str) -> Result<T> {
        let ok = self.ok()?;
        decode_json(&ok.body, what)
    }

    pub fn json_value(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

pub(crate) fn decode_json<T: DeserializeOwned>(body: &[u8], what: &str) -> Result<T> {
    serde_json::from_slice(body).map_err(|e| {
        if body.first().is_some_and(|b| *b == b'<') {
            RommError::NotRomm
        } else {
            RommError::decode(what, e)
        }
    })
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    headers
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs)
}

/// Query-string builder that supports repeated keys (`rom_ids=1&rom_ids=2`).
#[derive(Debug, Default, Clone)]
pub(crate) struct Query(pub Vec<(&'static str, String)>);

impl Query {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, key: &'static str, value: impl ToString) -> &mut Self {
        self.0.push((key, value.to_string()));
        self
    }

    pub fn opt(&mut self, key: &'static str, value: Option<impl ToString>) -> &mut Self {
        if let Some(v) = value {
            self.push(key, v);
        }
        self
    }

    pub fn flag(&mut self, key: &'static str, value: bool) -> &mut Self {
        self.push(key, if value { "true" } else { "false" })
    }

    pub fn many<T: ToString>(
        &mut self,
        key: &'static str,
        values: impl IntoIterator<Item = T>,
    ) -> &mut Self {
        for v in values {
            self.push(key, v);
        }
        self
    }

    pub fn as_slice(&self) -> &[(&'static str, String)] {
        &self.0
    }
}
