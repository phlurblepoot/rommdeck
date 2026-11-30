//! The error type every `rd-romm` call returns.
//!
//! HTTP statuses map to typed variants so callers can branch without looking
//! at numbers: a 401 means "reconnect", a 403 means a scope is missing, a 404
//! means "missing or hidden" (RomM answers both the same way), and so on.
//! Messages never contain the API token, and network errors have their URL
//! stripped so logging an error never leaks the server address.

use std::time::Duration;

use reqwest::StatusCode;
use serde_json::Value;

/// Shorthand for `Result<T, RommError>`.
pub type Result<T, E = RommError> = std::result::Result<T, E>;

/// Why a TLS handshake failed, as far as the UI needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsFailure {
    /// The certificate is not trusted by the platform (self-signed, an
    /// unknown CA, or a CA certificate used as the server's own). The UI can
    /// offer "trust this certificate?".
    Untrusted,
    /// The server's certificate does not match the pinned fingerprint.
    PinMismatch,
    /// The certificate has expired or is not yet valid.
    Expired,
    /// The certificate is not valid for this host name.
    WrongHost,
    /// Any other handshake failure.
    Other,
}

/// Every failure an `rd-romm` call can report.
#[derive(Debug, thiserror::Error)]
pub enum RommError {
    /// 401: no credential, or the token was revoked or has expired.
    #[error("the server did not accept the credentials (401)")]
    Unauthorized,

    /// 403: the token lacks a scope this request needs (or the account is disabled).
    #[error("the token lacks a permission this request needs (403){}", fmt_detail(.detail))]
    Forbidden { detail: Option<String> },

    /// 404: the item does not exist, or it is hidden from this user. RomM
    /// answers both the same way, so treat it as "no longer visible".
    #[error("not found (404){}", fmt_detail(.detail))]
    NotFound { detail: Option<String> },

    /// 409: a conflict. For `POST /api/saves` this means the slot moved since
    /// this device's last sync; `body` holds the server's JSON body.
    #[error("conflict (409){}", fmt_detail(.detail))]
    Conflict {
        detail: Option<String>,
        body: Option<Value>,
    },

    /// 413: the upload is larger than the server allows.
    #[error("the upload is too large for the server (413)")]
    TooLarge,

    /// 429: rate limited. RomM limits device pairing and code exchange per IP.
    #[error("rate limited by the server (429)")]
    RateLimited { retry_after: Option<Duration> },

    /// Another 4xx answer (usually 400 or 422): the request was rejected.
    #[error("the server rejected the request ({status}){}", fmt_detail(.detail))]
    BadRequest {
        status: u16,
        detail: Option<String>,
        body: Option<Value>,
    },

    /// The server runs a RomM version this client does not support.
    #[error("RomM {found} is not supported: RomM {minimum} or newer is required")]
    UnsupportedVersion { found: String, minimum: String },

    /// A 5xx answer.
    #[error("server error ({status}){}", fmt_detail(.detail))]
    Server { status: u16, detail: Option<String> },

    /// The request did not complete in time.
    #[error("the request timed out")]
    Timeout,

    /// The server could not be reached or the connection broke.
    #[error("network error: {0}")]
    Network(#[source] reqwest::Error),

    /// The TLS handshake failed.
    #[error("TLS error ({kind:?}): {message}")]
    Tls { kind: TlsFailure, message: String },

    /// A response body could not be decoded.
    #[error("could not decode {what}: {message}")]
    Decode { what: String, message: String },

    /// The address answered, but not like a RomM server (for example an HTML page).
    #[error("the server does not look like RomM")]
    NotRomm,

    /// The server address could not be parsed.
    #[error("invalid server address: {0}")]
    InvalidUrl(String),

    /// An argument was invalid before anything was sent.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// The user denied the device pairing request.
    #[error("the pairing request was denied")]
    AccessDenied,

    /// The device pairing code expired (or was already used).
    #[error("the pairing code expired")]
    ExpiredToken,

    /// A local file could not be read (for uploads from a file).
    #[error("local I/O error: {0}")]
    Io(#[from] std::io::Error),
}

fn fmt_detail(detail: &Option<String>) -> String {
    match detail {
        Some(d) if !d.is_empty() => format!(": {d}"),
        _ => String::new(),
    }
}

impl RommError {
    /// True when retrying later may succeed: network trouble, timeouts,
    /// rate limiting and 5xx answers.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::Network(_) | Self::RateLimited { .. } | Self::Server { .. }
        )
    }

    /// True when the server cannot be reached at all (the app is offline).
    pub fn is_offline(&self) -> bool {
        matches!(self, Self::Timeout | Self::Network(_))
    }

    /// True for 401: the token is gone and the user must reconnect.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, Self::Unauthorized)
    }

    /// True for 404 (missing or hidden).
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. })
    }

    /// True for 409.
    pub fn is_conflict(&self) -> bool {
        matches!(self, Self::Conflict { .. })
    }

    /// The HTTP status behind this error, when there is one.
    pub fn status(&self) -> Option<u16> {
        Some(match self {
            Self::Unauthorized => 401,
            Self::Forbidden { .. } => 403,
            Self::NotFound { .. } => 404,
            Self::Conflict { .. } => 409,
            Self::TooLarge => 413,
            Self::RateLimited { .. } => 429,
            Self::BadRequest { status, .. } | Self::Server { status, .. } => *status,
            _ => return None,
        })
    }

    pub(crate) fn decode(what: impl Into<String>, err: impl std::fmt::Display) -> Self {
        Self::Decode {
            what: what.into(),
            message: err.to_string(),
        }
    }

    /// Map a non-success status and its (JSON) body to an error.
    pub(crate) fn from_status(
        status: StatusCode,
        body: &[u8],
        retry_after: Option<Duration>,
    ) -> Self {
        let json: Option<Value> = serde_json::from_slice(body).ok();
        let detail = json.as_ref().and_then(detail_of);
        match status.as_u16() {
            401 => Self::Unauthorized,
            403 => Self::Forbidden { detail },
            404 => Self::NotFound { detail },
            409 => Self::Conflict { detail, body: json },
            413 => Self::TooLarge,
            429 => Self::RateLimited { retry_after },
            s if (400..500).contains(&s) => Self::BadRequest {
                status: s,
                detail,
                body: json,
            },
            s => Self::Server { status: s, detail },
        }
    }

    /// Classify a transport error from reqwest.
    pub(crate) fn from_reqwest(err: reqwest::Error) -> Self {
        if let Some(tls) = find_tls_error(&err) {
            return Self::Tls {
                kind: classify_tls(tls),
                message: tls.to_string(),
            };
        }
        if err.is_timeout() {
            return Self::Timeout;
        }
        if err.is_decode() {
            return Self::decode("response body", err.without_url());
        }
        Self::Network(err.without_url())
    }
}

/// The human-readable `detail` of a FastAPI error body.
pub(crate) fn detail_of(json: &Value) -> Option<String> {
    match json.get("detail")? {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn find_tls_error<'a>(err: &'a (dyn std::error::Error + 'static)) -> Option<&'a rustls::Error> {
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(err);
    while let Some(e) = current {
        if let Some(tls) = e.downcast_ref::<rustls::Error>() {
            return Some(tls);
        }
        // `io::Error::source()` skips the wrapped error itself, so look inside.
        if let Some(io) = e.downcast_ref::<std::io::Error>()
            && let Some(inner) = io.get_ref()
            && let Some(tls) = find_tls_error(inner)
        {
            return Some(tls);
        }
        current = e.source();
    }
    None
}

fn classify_tls(err: &rustls::Error) -> TlsFailure {
    use rustls::CertificateError as C;
    match err {
        rustls::Error::InvalidCertificate(cert) => match cert {
            C::UnknownIssuer | C::BadSignature | C::UnknownRevocationStatus => {
                TlsFailure::Untrusted
            }
            C::Expired
            | C::ExpiredContext { .. }
            | C::NotValidYet
            | C::NotValidYetContext { .. } => TlsFailure::Expired,
            C::NotValidForName | C::NotValidForNameContext { .. } => TlsFailure::WrongHost,
            C::ApplicationVerificationFailure => TlsFailure::PinMismatch,
            // webpki reports a typical `openssl req -x509` certificate (a CA
            // certificate used as the server's own) as `CaUsedAsEndEntity`.
            C::Other(other) => {
                let text = format!("{other:?}");
                if ["UnknownIssuer", "CaUsedAsEndEntity", "SelfSigned"]
                    .iter()
                    .any(|k| text.contains(k))
                {
                    TlsFailure::Untrusted
                } else {
                    TlsFailure::Other
                }
            }
            _ => TlsFailure::Other,
        },
        _ => TlsFailure::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_statuses() {
        let e = RommError::from_status(StatusCode::UNAUTHORIZED, b"{}", None);
        assert!(e.is_unauthorized());
        let e = RommError::from_status(StatusCode::FORBIDDEN, br#"{"detail":"Forbidden"}"#, None);
        assert!(matches!(e, RommError::Forbidden { detail: Some(ref d) } if d == "Forbidden"));
        let e = RommError::from_status(
            StatusCode::CONFLICT,
            br#"{"detail":"Slot has a newer save since your last sync"}"#,
            None,
        );
        assert!(e.is_conflict());
        let e = RommError::from_status(
            StatusCode::UNPROCESSABLE_ENTITY,
            br#"{"detail":[{"loc":["q"]}]}"#,
            None,
        );
        assert!(matches!(e, RommError::BadRequest { status: 422, .. }));
        let e = RommError::from_status(StatusCode::BAD_GATEWAY, b"<html>", None);
        assert!(matches!(
            e,
            RommError::Server {
                status: 502,
                detail: None
            }
        ));
        assert!(e.is_retryable());
    }
}
