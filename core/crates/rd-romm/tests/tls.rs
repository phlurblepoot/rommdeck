//! Certificate trust end to end, against an in-process HTTPS server that
//! presents a self-signed certificate (`tests/tls/`, test-only, valid until
//! 2126): the platform verifier rejects it, `fetch_certificate` reports its
//! fingerprint, a pinned client accepts exactly it and nothing else.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use rd_romm::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

const CERT: &[u8] = include_bytes!("tls/self-signed-cert.der");
const KEY: &[u8] = include_bytes!("tls/self-signed-key.test-only.der");
/// `openssl x509 -noout -fingerprint -sha256` of the certificate.
const OPENSSL_FINGERPRINT: &str = "48:AD:2E:88:37:B2:5F:05:D5:64:57:9E:6B:33:1A:E8:38:F2:B9:D1:DE:7C:F3:C6:BC:C0:86:DE:31:6F:D2:B4";

/// Serve a RomM-like heartbeat over TLS on a random local port.
fn start_https_server() -> ServerUrl {
    install_crypto_provider();
    let config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(CERT.to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(KEY.to_vec())),
        )
        .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(tcp) = stream else { continue };
            let config = config.clone();
            std::thread::spawn(move || {
                let conn = rustls::ServerConnection::new(config).unwrap();
                let mut tls = rustls::StreamOwned::new(conn, tcp);
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match tls.read(&mut chunk) {
                        Ok(0) | Err(_) => return, // the client gave up during the handshake
                        Ok(n) => request.extend_from_slice(&chunk[..n]),
                    }
                }
                let body = r#"{"SYSTEM":{"VERSION":"5.4.1"},"FILESYSTEM":{"TITLE_ID_EXTRACTION_ENABLED":true}}"#;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = tls.write_all(response.as_bytes());
                tls.conn.send_close_notify();
                let _ = tls.flush();
            });
        }
    });
    ServerUrl::parse(&format!("https://127.0.0.1:{port}")).unwrap()
}

fn config(trust: TrustPolicy) -> ClientConfig {
    ClientConfig {
        trust,
        connect_timeout: Duration::from_secs(5),
        heartbeat_timeout: Duration::from_secs(5),
        ..ClientConfig::default()
    }
}

#[tokio::test]
async fn platform_trust_rejects_a_self_signed_certificate() {
    let server = start_https_server();
    let client = RommClient::new(server, config(TrustPolicy::Platform)).unwrap();
    match client.heartbeat().await.unwrap_err() {
        RommError::Tls { kind, message } => assert_eq!(kind, TlsFailure::Untrusted, "{message}"),
        other => panic!("expected a TLS error, got {other:?}"),
    }
}

#[tokio::test]
async fn fetches_the_fingerprint_without_trusting_it() {
    let server = start_https_server();
    let cert = fetch_certificate(&server, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(cert.der, CERT);
    assert_eq!(cert.fingerprint, CertFingerprint::of_der(CERT));
    assert_eq!(cert.fingerprint.to_string(), OPENSSL_FINGERPRINT);

    let plain = ServerUrl::parse("http://127.0.0.1:9").unwrap();
    assert!(matches!(
        fetch_certificate(&plain, Duration::from_secs(1)).await,
        Err(RommError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn a_pinned_client_trusts_exactly_that_certificate() {
    let server = start_https_server();
    let pin = CertFingerprint::parse(OPENSSL_FINGERPRINT).unwrap();
    let pinned = RommClient::new(server.clone(), config(TrustPolicy::Pinned(pin))).unwrap();
    let info = pinned.heartbeat().await.unwrap();
    assert_eq!(info.version_string, "5.4.1");
    assert!(info.title_id_extraction);

    let wrong = CertFingerprint::of_der(b"some other certificate");
    let other = RommClient::new(server, config(TrustPolicy::Pinned(wrong))).unwrap();
    match other.heartbeat().await.unwrap_err() {
        RommError::Tls { kind, .. } => assert_eq!(kind, TlsFailure::PinMismatch),
        e => panic!("expected a pin mismatch, got {e:?}"),
    }
}
