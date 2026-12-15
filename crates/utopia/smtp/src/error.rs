//! Structured SMTP errors mirroring `Utopia\SMTP\Exception\*`.

use std::collections::BTreeMap;

use crate::reply::Reply;

/// Convenience result alias for [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Errors raised by [`crate::Client`], [`crate::Address`], [`crate::Envelope`], and
/// [`crate::Message`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// TCP dial, TLS handshake, or socket I/O failure.
    #[error("{0}")]
    Connection(String),
    /// Socket connect, read, or write timed out.
    #[error("{0}")]
    Timeout(String),
    /// Malformed SMTP reply, framing error, or security violation (e.g. STARTTLS injection).
    #[error("{0}")]
    Protocol(String),
    /// Server lacks a required ESMTP capability (`STARTTLS`, `AUTH`, `SMTPUTF8`, `SIZE`).
    #[error("{0}")]
    Capability(String),
    /// SASL authentication was rejected by the server.
    #[error("{message}")]
    Authentication {
        /// SMTP reply code (e.g. `535`, `454`), or `0` if none.
        code: u16,
        /// Server diagnostic text.
        message: String,
        /// Whether the rejection is permanent (`5xx`).
        permanent: bool,
    },
    /// Server rejected an SMTP transaction command (`MAIL FROM`, `RCPT TO`, `DATA`).
    #[error("{message}")]
    Transaction {
        /// The SMTP reply that aborted the transaction.
        reply: Reply,
        /// Human-readable summary of the refusal.
        message: String,
        /// Individual recipients refused prior to aborting.
        rejected: BTreeMap<String, Reply>,
    },
    /// The terminating `<CRLF>.<CRLF>` was already written and the server dropped, timed out,
    /// or answered `421`. The server may have queued the message, so callers MUST NOT blindly
    /// retry without deduplication.
    #[error("{0}")]
    Unconfirmed(String),
    /// Invalid address, envelope, header, attachment, or MIME message input.
    #[error("{0}")]
    Message(String),
}

impl Error {
    /// Whether retrying the exact same message cannot succeed (5xx refusal, missing capability,
    /// permanent auth refusal, or invalid message input).
    pub fn is_permanent(&self) -> bool {
        match self {
            Self::Transaction { reply, .. } => reply.code >= 500,
            Self::Capability(_) | Self::Message(_) => true,
            Self::Authentication { permanent, .. } => *permanent,
            Self::Connection(_) | Self::Timeout(_) | Self::Protocol(_) | Self::Unconfirmed(_) => false,
        }
    }

    /// Whether the delivery outcome is unknown because the connection failed after the
    /// terminating `DATA` dot was written.
    pub fn is_unconfirmed(&self) -> bool {
        matches!(self, Self::Unconfirmed(_))
    }

    /// Whether the failure is safe to retry (neither permanent nor post-dot [`Error::Unconfirmed`]).
    pub fn is_retryable(&self) -> bool {
        !self.is_permanent() && !self.is_unconfirmed()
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
