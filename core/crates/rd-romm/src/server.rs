//! Server addresses and URL building.
//!
//! Every URL is built from path segments, each percent-encoded on its own, so
//! names with `#`, `?`, spaces or brackets never break a request. RomM accepts
//! every path with or without a trailing slash; this client never adds one.

use std::fmt;

use url::Url;

use crate::error::{Result, RommError};

/// The base address of a RomM server, for example `https://romm.example.com`
/// or `http://192.168.1.20:8080`. RomM's API lives under `<base>/api/`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ServerUrl(Url);

impl ServerUrl {
    /// Parse what a user typed. A missing scheme means `https://`; plain
    /// `http://` is allowed. Query strings, fragments and credentials are
    /// rejected; a trailing `/api` or slash is dropped.
    pub fn parse(input: &str) -> Result<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(RommError::InvalidUrl("empty address".into()));
        }
        let with_scheme = if trimmed.contains("://") {
            trimmed.to_owned()
        } else {
            format!("https://{trimmed}")
        };
        let mut url = Url::parse(&with_scheme).map_err(|e| RommError::InvalidUrl(e.to_string()))?;
        match url.scheme() {
            "http" | "https" => {}
            other => {
                return Err(RommError::InvalidUrl(format!(
                    "unsupported scheme {other:?}"
                )));
            }
        }
        if url.host_str().is_none_or(str::is_empty) {
            return Err(RommError::InvalidUrl("missing host".into()));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(RommError::InvalidUrl(
                "credentials do not belong in the address".into(),
            ));
        }
        if url.query().is_some() || url.fragment().is_some() {
            return Err(RommError::InvalidUrl(
                "the address must not have a query or fragment".into(),
            ));
        }
        // Normalise the path to end with exactly one slash, dropping a trailing `api`.
        let mut segments: Vec<String> = url
            .path_segments()
            .map(|s| s.filter(|p| !p.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default();
        if segments
            .last()
            .is_some_and(|s| s.eq_ignore_ascii_case("api"))
        {
            segments.pop();
        }
        let path = if segments.is_empty() {
            "/".to_owned()
        } else {
            format!("/{}/", segments.join("/"))
        };
        url.set_path(&path);
        Ok(Self(url))
    }

    /// The addresses to try for what a user typed. With an explicit scheme
    /// that is the only one; without one, `https://` first and then
    /// `http://` (many home servers serve plain HTTP on the LAN). Probe each
    /// with a heartbeat and keep the first that answers like RomM.
    pub fn candidates(input: &str) -> Result<Vec<Self>> {
        let first = Self::parse(input)?;
        if input.contains("://") {
            return Ok(vec![first]);
        }
        let mut plain = first.0.clone();
        plain
            .set_scheme("http")
            .map_err(|_| RommError::InvalidUrl("cannot use http".into()))?;
        Ok(vec![first, Self(plain)])
    }

    /// The base URL (always ends with `/`).
    pub fn as_url(&self) -> &Url {
        &self.0
    }

    /// True for `https://` addresses.
    pub fn is_https(&self) -> bool {
        self.0.scheme() == "https"
    }

    /// The host name, for display and debug logs (never the full URL).
    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }

    /// The port, explicit or the scheme's default.
    pub fn port(&self) -> u16 {
        self.0.port_or_known_default().unwrap_or(443)
    }

    /// `<base>/api/<segments…>`, each segment percent-encoded.
    pub fn api(&self, segments: &[&str]) -> Url {
        let mut all = Vec::with_capacity(segments.len() + 1);
        all.push("api");
        all.extend_from_slice(segments);
        self.join_segments(&all)
    }

    /// `<base>/<segments…>`, each segment percent-encoded.
    pub fn join_segments(&self, segments: &[&str]) -> Url {
        let mut path = self.0.path().to_owned(); // ends with '/'
        let encoded: Vec<String> = segments.iter().map(|s| encode_path_segment(s)).collect();
        path.push_str(&encoded.join("/"));
        let mut url = self.0.clone();
        url.set_path(&path);
        url
    }

    /// Resolve a server-relative path that RomM returned unencoded, such as
    /// `path_cover_small` (`/assets/romm/resources/roms/…/small.png?ts=…`),
    /// `merged_screenshots[]`, `path_video` or `path_manual`. Each path
    /// segment is encoded; a `?key=value&…` tail is re-encoded as a query.
    ///
    /// Provider media paths from `ss_metadata.*_path` are relative to
    /// `/assets/romm/resources/`: use [`ServerUrl::resource_url`] for those.
    pub fn resolve_path(&self, server_path: &str) -> Url {
        let (path, query) = match server_path.split_once('?') {
            Some((p, q)) => (p, Some(q)),
            None => (server_path, None),
        };
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let mut url = self.join_segments(&segments);
        if let Some(q) = query {
            let mut pairs = url.query_pairs_mut();
            for pair in q.split('&').filter(|p| !p.is_empty()) {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                pairs.append_pair(k, v);
            }
        }
        url
    }

    /// A provider media path (relative to `/assets/romm/resources/`) as a URL.
    /// A path that already starts with `/assets/` is resolved as is.
    pub fn resource_url(&self, relative: &str) -> Url {
        if relative.starts_with("/assets/") || relative.starts_with("assets/") {
            self.resolve_path(relative)
        } else {
            self.resolve_path(&format!("/assets/romm/resources/{relative}"))
        }
    }
}

impl fmt::Display for ServerUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the trailing slash, as a user would type it.
        f.write_str(self.0.as_str().trim_end_matches('/'))
    }
}

impl fmt::Debug for ServerUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServerUrl({self})")
    }
}

impl std::str::FromStr for ServerUrl {
    type Err = RommError;
    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

/// Percent-encode one path segment strictly (RFC 3986): every byte except
/// the unreserved set `A-Z a-z 0-9 - . _ ~` is encoded, so `#`, `?`, `/`,
/// `%`, spaces, brackets and parentheses are all safe inside a file name.
pub fn encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len() * 3);
    for &b in segment.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(char::from(b"0123456789ABCDEF"[usize::from(b >> 4)]));
            out.push(char::from(b"0123456789ABCDEF"[usize::from(b & 0xF)]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_normalises_addresses() {
        let s = ServerUrl::parse("romm.local:8080").unwrap();
        assert_eq!(s.as_url().as_str(), "https://romm.local:8080/");
        assert_eq!(s.to_string(), "https://romm.local:8080");
        let s = ServerUrl::parse(" http://10.0.0.2:8541/api/ ").unwrap();
        assert_eq!(s.as_url().as_str(), "http://10.0.0.2:8541/");
        assert!(!s.is_https());
        let s = ServerUrl::parse("https://example.com/romm").unwrap();
        assert_eq!(
            s.api(&["heartbeat"]).as_str(),
            "https://example.com/romm/api/heartbeat"
        );
        assert!(ServerUrl::parse("ftp://x").is_err());
        assert!(ServerUrl::parse("https://u:p@x").is_err());
        assert!(ServerUrl::parse("https://x/?a=b").is_err());
        assert!(ServerUrl::parse("").is_err());
        let c = ServerUrl::candidates("192.168.1.20:8080").unwrap();
        assert_eq!(
            c.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["https://192.168.1.20:8080", "http://192.168.1.20:8080"]
        );
        assert_eq!(ServerUrl::candidates("http://h:1").unwrap().len(), 1);
    }

    #[test]
    fn encodes_awkward_file_names() {
        let s = ServerUrl::parse("http://h:1").unwrap();
        let url = s.api(&[
            "roms",
            "10",
            "files",
            "content",
            "Game #1 [USA] (Disc 1)?.bin",
        ]);
        assert_eq!(
            url.as_str(),
            "http://h:1/api/roms/10/files/content/Game%20%231%20%5BUSA%5D%20%28Disc%201%29%3F.bin"
        );
        assert_eq!(encode_path_segment("a/b%c"), "a%2Fb%25c");
        assert_eq!(encode_path_segment("Pokémon"), "Pok%C3%A9mon");
    }

    #[test]
    fn resolves_unencoded_server_paths() {
        let s = ServerUrl::parse("http://h:1").unwrap();
        let url = s.resolve_path(
            "/assets/romm/resources/roms/6/10/cover/small.png?ts=2026-11-30 17:43:41+00:00",
        );
        assert_eq!(
            url.as_str(),
            "http://h:1/assets/romm/resources/roms/6/10/cover/small.png?ts=2026-11-30+17%3A43%3A41%2B00%3A00"
        );
        let url = s.resource_url("roms/6/10/ss/fanart #1.png");
        assert_eq!(
            url.as_str(),
            "http://h:1/assets/romm/resources/roms/6/10/ss/fanart%20%231.png"
        );
    }
}
