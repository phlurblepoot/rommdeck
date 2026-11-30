//! Fetching artwork over HTTP.
//!
//! RomM serves covers and screenshots through nginx under
//! `/assets/romm/resources/…` without authentication, so no token is sent.
//! Requests to the RomM server honour the client's [`TrustPolicy`] (a pinned
//! self-signed certificate keeps working); other hosts (provider cover URLs)
//! use the platform's trust store.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail};
use rd_romm::{CertFingerprint, RommClient, ServerUrl, TrustPolicy};
use reqwest::Url;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

/// Largest image accepted, so a wrong URL cannot exhaust memory.
pub const MAX_IMAGE_BYTES: usize = 32 << 20;

pub(crate) struct Fetcher {
    server: ServerUrl,
    server_http: reqwest::Client,
    other_http: reqwest::Client,
}

impl Fetcher {
    pub fn new(client: &RommClient) -> anyhow::Result<Self> {
        rd_romm::install_crypto_provider();
        let cfg = client.config();
        let builder = || {
            reqwest::Client::builder()
                .user_agent(format!(
                    "{}/{} ({})",
                    cfg.client_name,
                    cfg.client_version,
                    std::env::consts::OS
                ))
                .connect_timeout(cfg.connect_timeout)
                .read_timeout(cfg.read_timeout)
                .timeout(Duration::from_secs(120))
        };
        let mut server_builder = builder();
        if let TrustPolicy::Pinned(pin) = &cfg.trust {
            server_builder = server_builder.tls_backend_preconfigured(pinned_config(*pin)?);
        }
        Ok(Self {
            server: client.server().clone(),
            server_http: server_builder
                .build()
                .context("building the media HTTP client")?,
            other_http: builder()
                .build()
                .context("building the media HTTP client")?,
        })
    }

    /// The URL for a path RomM returned: an absolute URL as is, a
    /// server-relative path (`/assets/romm/resources/…?ts=…`) against the
    /// server, and a bare provider path relative to `/assets/romm/resources/`.
    pub fn url_for(&self, server_path: &str) -> anyhow::Result<Url> {
        let p = server_path.trim();
        if p.is_empty() {
            bail!("empty media path");
        }
        if p.starts_with("http://") || p.starts_with("https://") {
            return Url::parse(p).context("invalid media URL");
        }
        Ok(if p.starts_with('/') {
            self.server.resolve_path(p)
        } else {
            self.server.resource_url(p)
        })
    }

    fn http_for(&self, url: &Url) -> &reqwest::Client {
        let base = self.server.as_url();
        if url.host_str() == base.host_str()
            && url.port_or_known_default() == base.port_or_known_default()
        {
            &self.server_http
        } else {
            &self.other_http
        }
    }

    /// Fetch the bytes of an image, refusing HTML pages (a bare resource path
    /// answers with the web app and status 200) and anything over `max_bytes`.
    pub async fn fetch(&self, server_path: &str, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
        let url = self.url_for(server_path)?;
        let mut resp = self
            .http_for(&url)
            .get(url.clone())
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("fetching artwork: {}", e.without_url()))?;
        let status = resp.status();
        if !status.is_success() {
            bail!("fetching artwork: HTTP {}", status.as_u16());
        }
        let is_html = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim_start().starts_with("text/html"));
        if is_html {
            bail!("the server answered with a web page, not an image");
        }
        if resp
            .content_length()
            .is_some_and(|len| len > max_bytes as u64)
        {
            bail!("the image is larger than {max_bytes} bytes");
        }
        let mut out = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| anyhow::anyhow!("fetching artwork: {}", e.without_url()))?
        {
            if out.len() + chunk.len() > max_bytes {
                bail!("the image is larger than {max_bytes} bytes");
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }
}

// The pinned verifier mirrors `rd_romm::tls` (which keeps its rustls config
// crate-private): exactly the certificate with the pinned SHA-256, nothing else.

fn provider() -> Arc<CryptoProvider> {
    CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::ring::default_provider()))
}

fn pinned_config(pin: CertFingerprint) -> anyhow::Result<rustls::ClientConfig> {
    let provider = provider();
    let verifier = Arc::new(PinnedVerifier {
        pin,
        provider: provider.clone(),
    });
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

#[derive(Debug)]
struct PinnedVerifier {
    pin: CertFingerprint,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if CertFingerprint::of_der(end_entity.as_ref()) == self.pin {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
