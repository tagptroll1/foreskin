//! What can go wrong while looking up a release or installing it.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network error: {0}")]
    Network(String),
    #[error("GitHub answered with HTTP status {0}")]
    Status(u16),
    #[error("the release JSON is not valid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("'{0}' is not a version")]
    BadVersion(String),
    #[error("this installation cannot update itself")]
    Unsupported,
    #[error("release {0} has no download for this installation")]
    NoAsset(String),
    #[error("the release has no SHA256SUMS file, so the download cannot be checked")]
    NoChecksums,
    #[error("SHA256SUMS has no line for {0}")]
    ChecksumMissing(String),
    #[error("the download of {0} does not match its SHA-256")]
    ChecksumMismatch(String),
    #[error("{} is not writable", .0.display())]
    NotWritable(PathBuf),
    #[error("the update was cancelled")]
    Cancelled,
    #[error("the downloaded archive is not usable: {0}")]
    BadArchive(String),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(code) => Self::Status(code),
            other => Self::Network(other.to_string()),
        }
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        Self::BadArchive(error.to_string())
    }
}
