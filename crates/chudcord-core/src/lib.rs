pub mod config;
pub mod crypto;
pub mod events;
pub mod identity;
pub mod model;
pub mod theme;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("cryptographic error: {0}")]
    Crypto(String),
    #[error("invalid signature or certificate: {0}")]
    InvalidSignature(String),
    #[error("invalid encoding or format: {0}")]
    InvalidFormat(String),
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
