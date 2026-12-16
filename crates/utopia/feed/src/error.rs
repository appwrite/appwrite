//! Error types for `utopia-feed`, matching `Utopia\Feed\Exception\*`.

use thiserror::Error;

/// Every failure a feed store, cursor, producer, server or remote reader can report.
#[derive(Debug, Error)]
pub enum Error {
    /// Invalid feed name, source, event ID, query parameter, or malformed event payload
    /// (`Utopia\Feed\Exception\Invalid`).
    #[error("{0}")]
    Invalid(String),
    /// A backend (Redis or HTTP) rejected or failed the operation
    /// (`Utopia\Feed\Exception\Transport`).
    #[error("{message}")]
    Transport {
        /// Human-readable description of the transport failure.
        message: String,
        /// Optional HTTP status code when reported by a remote feed.
        status: Option<u16>,
    },
    /// Operation unsupported by this feed implementation (`Utopia\Feed\Exception\Unsupported`).
    #[error("{0}")]
    Unsupported(String),
}

impl Error {
    /// Constructs a [`Error::Transport`] without an HTTP status code.
    pub fn transport(message: impl Into<String>) -> Self {
        Self::Transport { message: message.into(), status: None }
    }

    /// Constructs a [`Error::Transport`] carrying an HTTP status code.
    pub fn http_status(message: impl Into<String>, status: u16) -> Self {
        Self::Transport { message: message.into(), status: Some(status) }
    }
}

/// Convenience result alias for `utopia-feed`.
pub type Result<T> = std::result::Result<T, Error>;
