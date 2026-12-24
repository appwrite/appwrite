//! What can go wrong, and who is to blame for it.

/// What a [`Listener`](crate::Listener) stops a run with.
pub type Interrupt = Box<dyn std::error::Error + Send + Sync>;

/// A `Result` with this crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a probe, an encode or a packaging job did not finish.
#[derive(Debug, thiserror::Error)]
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
    /// A listener stopped the run.
    #[error(transparent)]
    Interrupted(Interrupt),
}

/// Work that did not finish: a command failed or timed out, a directory could
/// not be created, or an expected artifact was never written.
#[derive(Debug, Clone, Default, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Failure {
    /// What happened.
    pub message: String,
    /// The command that failed, when one was run, without the credentials it
    /// carried.
    pub command: Vec<String>,
    /// The tail of what the command complained about, without those credentials.
    pub output: String,
    /// The command's exit code: 128 plus the signal for one that was stopped.
    pub code: i32,
}

impl Failure {
    /// A failure that no command took part in.
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), ..Self::default() }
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
        Self::Runtime(Failure::new(message))
    }
}
