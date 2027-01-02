//! What can go wrong, and who is to blame for it.

/// What a [`Listener`](crate::Listener) stops a run with.
pub type Interrupt = Box<dyn std::error::Error + Send + Sync>;

/// A `Result` with this crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a probe, an encode or a packaging job did not finish.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A source is missing, unreadable or unusable, or a setting is invalid.
    #[error("{0}")]
    Input(String),
    /// What was asked for cannot be done, or not the way it was asked.
    #[error("{0}")]
    Unsupported(String),
    /// Work was attempted and did not finish.
    #[error(transparent)]
    Runtime(#[from] Failure),
    /// A listener stopped the run. Nothing else is reported this way.
    #[error(transparent)]
    Interrupted(Interrupt),
}

/// What kind of failure a [`Failure`] is, for a caller that acts on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cause {
    /// The command could not be started.
    Start,
    /// The command ran for longer than it was allowed to.
    Timeout,
    /// The command ended by itself, with this exit code.
    Exit(i32),
    /// Something outside the command ended it, with this signal. A machine out of
    /// memory does: it says nothing about the source.
    Signal(i32),
    /// Files could not be written or read back, or are not what was expected.
    Output,
    /// A service that was asked did not answer, or refused.
    Service,
}

/// Work that did not finish: a command failed or timed out, a directory could
/// not be created, or an expected artifact was never written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
#[non_exhaustive]
pub struct Failure {
    /// What kind of failure it is.
    pub cause: Cause,
    /// What happened.
    pub message: String,
    /// The command that failed, when one was run, without the credentials it
    /// carried.
    pub command: Vec<String>,
    /// The tail of what the command complained about, without those credentials.
    pub output: String,
}

impl Failure {
    /// A failure that no command took part in.
    pub fn new(cause: Cause, message: impl Into<String>) -> Self {
        Self { cause, message: message.into(), command: Vec::new(), output: String::new() }
    }
}

impl Error {
    pub(crate) fn input(message: impl Into<String>) -> Self {
        Self::Input(message.into())
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::Unsupported(message.into())
    }

    pub(crate) fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime(Failure::new(Cause::Output, message))
    }
}
