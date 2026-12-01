//! Structured SMTP errors mirroring `Utopia\SMTP\Exception\*`.

use std::collections::BTreeMap;

use crate::reply::Reply;

pub type Result<T> = std::result::Result<T, Error>;

/// Errors raised by [`crate::Client`] and message/envelope construction.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Connection(String),
    #[error("{0}")]
    Timeout(String),
    #[error("{0}")]
    Protocol(String),
    #[error("{0}")]
    Capability(String),
    #[error("{message}")]
    Authentication { code: u16, message: String, permanent: bool },
    #[error("{message}")]
    Transaction { reply: Reply, message: String, rejected: BTreeMap<String, Reply> },
    /// The terminating `<CRLF>.<CRLF>` was already written and the server dropped or sent 421:
    /// the server may have queued the message, so a kept-socket retry must NOT resend it.
    #[error("{0}")]
    Unconfirmed(String),
    #[error("{0}")]
    Message(String),
}

impl Error {
    /// Whether the server said (with a 5xx reply or missing required capability) that retrying
    /// the exact same message cannot succeed.
    pub fn is_permanent(&self) -> bool {
        match self {
            Self::Transaction { reply, .. } => reply.code >= 500,
            Self::Capability(_) => true,
            Self::Authentication { permanent, .. } => *permanent,
            Self::Connection(_) | Self::Timeout(_) | Self::Protocol(_) | Self::Unconfirmed(_) | Self::Message(_) => {
                false
            }
        }
    }

    /// SMTP reply code behind the failure, or `0` when no reply stands behind it.
    pub fn code(&self) -> u16 {
        match self {
            Self::Transaction { reply, .. } => reply.code,
            Self::Authentication { code, .. } => *code,
            _ => 0,
        }
    }

    /// Whether this error indicates a kept-alive session died *before* the message dot was written.
    pub fn is_stale_pre_dot(&self) -> bool {
        matches!(
            self,
            Self::Connection(_) | Self::Protocol(_) | Self::Transaction { reply: Reply { code: 421, .. }, .. }
        )
    }
}
