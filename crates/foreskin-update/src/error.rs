//! What can go wrong while looking up a release.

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
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(code) => Self::Status(code),
            other => Self::Network(other.to_string()),
        }
    }
}
