//! Streaming, resumable downloads (design 02 §2.6).
//!
//! ROM files are served by nginx (`X-Accel-Redirect`), so `Range` and
//! `If-Range` work. A downloader keeps a `.part` file and the validator
//! (`ETag`, else `Last-Modified`) it got, and resumes with
//! [`DownloadRequest::resume`]. If the file changed on the server, the server
//! ignores the range and answers 200 with the whole file: check
//! [`Download::offset`] and start the part file over when it is 0.

use bytes::Bytes;
use futures::stream::BoxStream;
use futures::{StreamExt, TryStreamExt};
use rd_model::FileId;
use reqwest::StatusCode;
use reqwest::header::{
    ACCEPT_ENCODING, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG,
    HeaderValue, IF_RANGE, LAST_MODIFIED, RANGE,
};
use url::Url;

use crate::client::RommClient;
use crate::error::{Result, RommError};
use crate::ids::FirmwareId;

/// A cache validator for `If-Range`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Validator {
    /// A strong `ETag`, quotes included (`"6b0db5a6-40000"`).
    ETag(String),
    /// An HTTP date, as the server sent it in `Last-Modified`.
    LastModified(String),
}

impl Validator {
    fn header_value(&self) -> &str {
        match self {
            Self::ETag(v) | Self::LastModified(v) => v,
        }
    }
}

/// What part of a file to fetch.
#[derive(Debug, Clone, Default)]
pub struct DownloadRequest {
    /// First byte wanted; 0 fetches the whole file.
    pub start: u64,
    /// Send `If-Range` with this validator, so a changed file comes back whole.
    pub if_range: Option<Validator>,
}

impl DownloadRequest {
    /// The whole file.
    pub fn full() -> Self {
        Self::default()
    }

    /// Continue from `start`, but only if the file still matches `validator`.
    pub fn resume(start: u64, validator: Option<Validator>) -> Self {
        Self {
            start,
            if_range: validator,
        }
    }
}

/// How the server answered a download request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadKind {
    /// 200: the whole file follows (even if a range was asked for).
    Full,
    /// 206: the requested range follows.
    Partial,
    /// 416: the range starts at or past the end. If `total_length` equals the
    /// local size, the file is already complete.
    RangeNotSatisfiable,
}

/// An open download: headers plus a byte stream.
pub struct Download {
    pub status: u16,
    pub kind: DownloadKind,
    /// Offset in the file of the first byte of `stream` (0 unless `Partial`).
    pub offset: u64,
    /// Bytes in this response body, when known.
    pub content_length: Option<u64>,
    /// Size of the whole file, when known (from `Content-Range` or, for a
    /// full response, `Content-Length`).
    pub total_length: Option<u64>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub content_type: Option<String>,
    /// File name from `Content-Disposition` or `X-Save-Path`, when sent.
    pub file_name: Option<String>,
    stream: BoxStream<'static, Result<Bytes>>,
}

impl std::fmt::Debug for Download {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Download")
            .field("status", &self.status)
            .field("kind", &self.kind)
            .field("offset", &self.offset)
            .field("content_length", &self.content_length)
            .field("total_length", &self.total_length)
            .field("etag", &self.etag)
            .finish_non_exhaustive()
    }
}

impl Download {
    /// The validator to resume with later: a strong ETag, else Last-Modified.
    pub fn validator(&self) -> Option<Validator> {
        match &self.etag {
            Some(tag) if !tag.starts_with("W/") => Some(Validator::ETag(tag.clone())),
            _ => self.last_modified.clone().map(Validator::LastModified),
        }
    }

    /// The body as a stream of chunks.
    pub fn into_stream(self) -> BoxStream<'static, Result<Bytes>> {
        self.stream
    }

    /// Read the whole body into memory (for small files such as saves).
    pub async fn bytes(self) -> Result<Bytes> {
        let mut buf = Vec::with_capacity(self.content_length.unwrap_or(0).min(64 << 20) as usize);
        let mut stream = self.stream;
        while let Some(chunk) = stream.next().await {
            buf.extend_from_slice(&chunk?);
        }
        Ok(Bytes::from(buf))
    }
}

fn header_str(
    headers: &reqwest::header::HeaderMap,
    name: impl reqwest::header::AsHeaderName,
) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// Parse `bytes 100-262143/262144` (or `bytes */262144`).
fn parse_content_range(v: &str) -> Option<(Option<u64>, Option<u64>)> {
    let rest = v.trim().strip_prefix("bytes")?.trim();
    let (range, total) = rest.split_once('/')?;
    let total = total.trim().parse().ok();
    let start = if range.trim() == "*" {
        None
    } else {
        range
            .split_once('-')
            .and_then(|(s, _)| s.trim().parse().ok())
    };
    Some((start, total))
}

fn file_name_from_disposition(v: &str) -> Option<String> {
    // Prefer RFC 5987 `filename*=UTF-8''…`, else `filename="…"`.
    for part in v.split(';').map(str::trim) {
        if let Some(enc) = part.strip_prefix("filename*=") {
            let value = enc.split("''").nth(1).unwrap_or(enc);
            return Some(percent_decode(value.trim_matches('"')));
        }
    }
    for part in v.split(';').map(str::trim) {
        if let Some(name) = part.strip_prefix("filename=") {
            return Some(percent_decode(name.trim_matches('"')));
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl RommClient {
    /// Open a (possibly ranged) download of any content URL on this server.
    /// Not counted against the API concurrency limit.
    pub(crate) async fn open_download(
        &self,
        url: Url,
        request: &DownloadRequest,
    ) -> Result<Download> {
        let mut rb = self
            .request(reqwest::Method::GET, url)
            // Byte offsets must match the file: never let a proxy compress.
            .header(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
        if request.start > 0 {
            rb = rb.header(RANGE, format!("bytes={}-", request.start));
            if let Some(v) = &request.if_range {
                rb = rb.header(IF_RANGE, v.header_value());
            }
        }
        let resp = self.send_streaming(rb).await?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let content_length = header_str(&headers, CONTENT_LENGTH).and_then(|v| v.parse().ok());
        let content_range =
            header_str(&headers, CONTENT_RANGE).and_then(|v| parse_content_range(&v));
        let (kind, offset, total_length) = match status {
            StatusCode::PARTIAL_CONTENT => {
                let (start, total) = content_range.unwrap_or((None, None));
                let start =
                    start.ok_or_else(|| RommError::decode("Content-Range", "missing start"))?;
                if start != request.start {
                    return Err(RommError::decode(
                        "Content-Range",
                        format!("asked for byte {}, got {start}", request.start),
                    ));
                }
                (DownloadKind::Partial, start, total)
            }
            StatusCode::RANGE_NOT_SATISFIABLE => (
                DownloadKind::RangeNotSatisfiable,
                request.start,
                content_range.and_then(|(_, t)| t),
            ),
            _ => (DownloadKind::Full, 0, content_length),
        };
        let file_name = header_str(&headers, "x-save-path")
            .map(|p| percent_decode(&p))
            .or_else(|| {
                header_str(&headers, CONTENT_DISPOSITION)
                    .and_then(|v| file_name_from_disposition(&v))
            });
        let stream = if kind == DownloadKind::RangeNotSatisfiable {
            futures::stream::empty().boxed()
        } else {
            resp.bytes_stream().map_err(RommError::from_reqwest).boxed()
        };
        Ok(Download {
            status: status.as_u16(),
            kind,
            offset,
            content_length: if kind == DownloadKind::RangeNotSatisfiable {
                Some(0)
            } else {
                content_length
            },
            total_length,
            etag: header_str(&headers, ETAG),
            last_modified: header_str(&headers, LAST_MODIFIED),
            content_type: header_str(&headers, CONTENT_TYPE),
            file_name,
            stream,
        })
    }

    /// Download one ROM file: `GET /api/roms/{file_id}/files/content/{file_name}`.
    /// `file_name` is the file's name; it is percent-encoded here.
    pub async fn download_rom_file(
        &self,
        file_id: FileId,
        file_name: &str,
        request: &DownloadRequest,
    ) -> Result<Download> {
        let url = self.api(&["roms", &file_id.to_string(), "files", "content", file_name]);
        self.open_download(url, request).await
    }

    /// Download a firmware file: `GET /api/firmware/{id}/content/{file_name}`.
    pub async fn download_firmware(
        &self,
        id: FirmwareId,
        file_name: &str,
        request: &DownloadRequest,
    ) -> Result<Download> {
        let url = self.api(&["firmware", &id.to_string(), "content", file_name]);
        self.open_download(url, request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_range() {
        assert_eq!(
            parse_content_range("bytes 100-262143/262144"),
            Some((Some(100), Some(262144)))
        );
        assert_eq!(
            parse_content_range("bytes */262144"),
            Some((None, Some(262144)))
        );
        assert_eq!(parse_content_range("bytes 0-9/*"), Some((Some(0), None)));
        assert_eq!(parse_content_range("items 1-2/3"), None);
    }

    #[test]
    fn parses_disposition_names() {
        let v = r#"attachment; filename="Twin%20Discs%20%28USA%29.bin"; filename*=UTF-8''Twin%20Discs%20%28USA%29%20%231.bin"#;
        assert_eq!(
            file_name_from_disposition(v).as_deref(),
            Some("Twin Discs (USA) #1.bin")
        );
        assert_eq!(
            file_name_from_disposition(r#"attachment; filename="a b.srm""#).as_deref(),
            Some("a b.srm")
        );
    }
}
