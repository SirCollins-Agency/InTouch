use thiserror::Error;

/// Result alias used throughout the InTouch core.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors surfaced by the InTouch core.
#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),

    #[error("invalid encoding: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("invalid identifier: {0}")]
    InvalidIdentity(String),

    #[error("invalid handle: {0}")]
    InvalidHandle(String),

    #[error("invalid invite: {0}")]
    InvalidInvite(String),

    #[error("invite has expired")]
    InviteExpired,

    #[error("invalid envelope: {0}")]
    InvalidEnvelope(String),

    #[error("invalid profile: {0}")]
    InvalidProfile(String),

    #[error("invalid space: {0}")]
    InvalidSpace(String),

    #[error("permission denied: {0}")]
    PermissionDenied(String),

    #[error("QR error: {0}")]
    Qr(String),

    #[error("cryptographic operation failed: {0}")]
    Crypto(String),

    #[error("vault error: {0}")]
    Vault(String),

    #[error("wrong passphrase or corrupted vault")]
    WrongPassphrase,

    #[error("not found: {0}")]
    NotFound(String),

    #[error("already exists: {0}")]
    Conflict(String),

    #[error("relay error: {0}")]
    Relay(String),

    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u32),

    #[error("invalid UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}
