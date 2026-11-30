//! TLS setup: the `ring` crypto provider, the platform verifier (default) and
//! certificate pinning for servers with a self-signed certificate.
//!
//! When the user trusts a self-signed certificate, RommDeck stores its SHA-256
//! fingerprint. A client built with [`TrustPolicy::Pinned`] then accepts
//! exactly that certificate and nothing else: no CA, no other certificate,
//! and (because the certificate is pinned) no host-name check.

use std::fmt;
use std::sync::{Arc, Mutex, Once};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};

use crate::error::{Result, RommError};
use crate::server::ServerUrl;

/// Install `ring` as the process-wide rustls crypto provider, once. Safe to
/// call many times; "already installed" (by us or by someone else) is fine.
pub fn install_crypto_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn provider() -> Arc<CryptoProvider> {
    install_crypto_provider();
    CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::ring::default_provider()))
}

/// The SHA-256 fingerprint of a DER-encoded certificate.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CertFingerprint(pub [u8; 32]);

impl CertFingerprint {
    /// Fingerprint of a DER certificate.
    pub fn of_der(der: &[u8]) -> Self {
        Self(Sha256::digest(der).into())
    }

    /// Parse hex, with or without `:` separators, in any case.
    pub fn parse(s: &str) -> Result<Self> {
        let clean: String = s
            .chars()
            .filter(|c| !matches!(c, ':' | ' ' | '-'))
            .collect();
        let bytes = hex::decode(&clean)
            .map_err(|e| RommError::InvalidInput(format!("fingerprint: {e}")))?;
        let arr: [u8; 32] = bytes.try_into().map_err(|_| {
            RommError::InvalidInput("fingerprint must be 32 bytes (SHA-256)".into())
        })?;
        Ok(Self(arr))
    }

    /// Lower-case hex without separators (for storage).
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

impl fmt::Display for CertFingerprint {
    /// Upper-case hex pairs separated by `:`, as browsers show it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(|b| format!("{b:02X}")).collect();
        f.write_str(&parts.join(":"))
    }
}

impl fmt::Debug for CertFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CertFingerprint({})", self.to_hex())
    }
}

/// How the client decides whether to trust a server's certificate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TrustPolicy {
    /// The operating system's trust store and rules (the default).
    #[default]
    Platform,
    /// Exactly the certificate with this SHA-256 fingerprint, nothing else.
    Pinned(CertFingerprint),
}

/// What [`fetch_certificate`] saw, for a "trust this certificate?" prompt.
#[derive(Debug, Clone)]
pub struct ServerCertificate {
    /// SHA-256 of the server's leaf certificate.
    pub fingerprint: CertFingerprint,
    /// The leaf certificate, DER-encoded.
    pub der: Vec<u8>,
}

/// Accepts exactly one certificate, identified by its SHA-256 fingerprint.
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

/// Records the leaf certificate and then aborts the handshake, so nothing is
/// ever sent over a connection we have not decided to trust.
#[derive(Debug)]
struct CaptureVerifier {
    seen: Mutex<Option<Vec<u8>>>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for CaptureVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if let Ok(mut seen) = self.seen.lock() {
            *seen = Some(end_entity.as_ref().to_vec());
        }
        Err(rustls::Error::General("certificate captured".into()))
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

fn config_with_verifier(verifier: Arc<dyn ServerCertVerifier>) -> Result<rustls::ClientConfig> {
    let mut config = rustls::ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| RommError::Tls {
            kind: crate::error::TlsFailure::Other,
            message: e.to_string(),
        })?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

/// A rustls config that trusts exactly the pinned certificate.
pub(crate) fn pinned_config(pin: CertFingerprint) -> Result<rustls::ClientConfig> {
    config_with_verifier(Arc::new(PinnedVerifier {
        pin,
        provider: provider(),
    }))
}

/// Connect to `server` and report its certificate's fingerprint without
/// trusting it, for the "trust this certificate?" prompt. The handshake is
/// aborted as soon as the certificate arrives, so no request is sent.
pub async fn fetch_certificate(
    server: &ServerUrl,
    timeout: std::time::Duration,
) -> Result<ServerCertificate> {
    if !server.is_https() {
        return Err(RommError::InvalidInput(
            "plain http:// has no certificate".into(),
        ));
    }
    let verifier = Arc::new(CaptureVerifier {
        seen: Mutex::new(None),
        provider: provider(),
    });
    let config = config_with_verifier(verifier.clone())?;
    let client = reqwest::Client::builder()
        .tls_backend_preconfigured(config)
        .connect_timeout(timeout)
        .timeout(timeout)
        .build()
        .map_err(RommError::from_reqwest)?;
    let result = client.head(server.api(&["heartbeat"])).send().await;
    let captured = verifier.seen.lock().ok().and_then(|mut s| s.take());
    match (captured, result) {
        (Some(der), _) => Ok(ServerCertificate {
            fingerprint: CertFingerprint::of_der(&der),
            der,
        }),
        (None, Err(e)) => Err(RommError::from_reqwest(e)),
        (None, Ok(_)) => Err(RommError::Tls {
            kind: crate::error::TlsFailure::Other,
            message: "the server presented no certificate".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_round_trips() {
        let fp = CertFingerprint::of_der(b"not really a certificate");
        let shown = fp.to_string();
        assert_eq!(shown.len(), 32 * 3 - 1);
        assert_eq!(CertFingerprint::parse(&shown).unwrap(), fp);
        assert_eq!(CertFingerprint::parse(&fp.to_hex()).unwrap(), fp);
        assert!(CertFingerprint::parse("abcd").is_err());
    }

    #[test]
    fn pinned_verifier_accepts_only_the_pinned_certificate() {
        let good = CertificateDer::from(b"certificate A".to_vec());
        let bad = CertificateDer::from(b"certificate B".to_vec());
        let verifier = PinnedVerifier {
            pin: CertFingerprint::of_der(good.as_ref()),
            provider: provider(),
        };
        let name = ServerName::try_from("romm.local").unwrap();
        let now = UnixTime::now();
        assert!(
            verifier
                .verify_server_cert(&good, &[], &name, &[], now)
                .is_ok()
        );
        let err = verifier
            .verify_server_cert(&bad, &[], &name, &[], now)
            .unwrap_err();
        assert!(matches!(
            err,
            rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure
            )
        ));
    }

    #[test]
    fn builds_pinned_config() {
        let config = pinned_config(CertFingerprint([7; 32])).unwrap();
        assert_eq!(config.alpn_protocols.len(), 2);
    }
}
