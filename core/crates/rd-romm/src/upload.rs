//! Upload bodies for multipart requests: bytes in memory or a file on disk.

use std::path::PathBuf;

use bytes::Bytes;
use reqwest::multipart::Part;

use crate::error::Result;

/// Where an upload's bytes come from. Files are streamed, not loaded.
#[derive(Debug, Clone)]
pub enum UploadSource {
    Bytes(Bytes),
    File(PathBuf),
}

impl UploadSource {
    /// The size in bytes (reads file metadata).
    pub async fn len(&self) -> Result<u64> {
        Ok(match self {
            Self::Bytes(b) => b.len() as u64,
            Self::File(p) => tokio::fs::metadata(p).await?.len(),
        })
    }

    /// A multipart part named after `file_name` (what the server stores).
    pub(crate) async fn part(&self, file_name: &str) -> Result<(Part, u64)> {
        let (part, len) = match self {
            Self::Bytes(b) => (
                Part::stream_with_length(b.clone(), b.len() as u64),
                b.len() as u64,
            ),
            Self::File(p) => {
                let file = tokio::fs::File::open(p).await?;
                let len = file.metadata().await?.len();
                (Part::stream_with_length(file, len), len)
            }
        };
        let part = part
            .file_name(file_name.to_owned())
            .mime_str("application/octet-stream")
            .map_err(crate::error::RommError::from_reqwest)?;
        Ok((part, len))
    }
}

impl From<Vec<u8>> for UploadSource {
    fn from(v: Vec<u8>) -> Self {
        Self::Bytes(Bytes::from(v))
    }
}

impl From<Bytes> for UploadSource {
    fn from(b: Bytes) -> Self {
        Self::Bytes(b)
    }
}

impl From<&'static [u8]> for UploadSource {
    fn from(b: &'static [u8]) -> Self {
        Self::Bytes(Bytes::from_static(b))
    }
}

impl From<PathBuf> for UploadSource {
    fn from(p: PathBuf) -> Self {
        Self::File(p)
    }
}

/// A named file to upload: the name is what the server stores it as.
#[derive(Debug, Clone)]
pub struct UploadFile {
    pub file_name: String,
    pub source: UploadSource,
}

impl UploadFile {
    pub fn new(file_name: impl Into<String>, source: impl Into<UploadSource>) -> Self {
        Self {
            file_name: file_name.into(),
            source: source.into(),
        }
    }
}
