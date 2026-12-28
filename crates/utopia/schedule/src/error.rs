//! The error type of the scheduler, its triggers and its stores.

/// An error raised by code the scheduler calls on the caller's behalf: a
/// [`Source`](crate::Source) that cannot list or build its schedules, or a dispatch handler
/// that cannot take a hand-over.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Why a scheduling operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A cron expression that does not parse, or that never matches a date.
    #[error("{0}")]
    Cron(String),
    /// An [`Interval`](crate::Interval) shorter than a second.
    #[error("Interval must be at least 1 second")]
    Interval,
    /// [`Options`](crate::Options) whose cadences do not fit together.
    #[error("{0}")]
    Options(&'static str),
    /// A stored claim that cannot be read: the field, and the text found in it.
    #[error("Claim field `{field}` holds {value:?}, which is not a moment")]
    Claim {
        /// The field of the record.
        field: &'static str,
        /// What the field holds.
        value: String,
    },
    /// The Redis DSN passed to [`RedisConfig::parse`](crate::RedisConfig::parse) or
    /// [`RedisStore::connect`](crate::RedisStore::connect) is invalid.
    #[error("{0}")]
    Dsn(String),
    /// The Redis connection of a [`RedisStore`](crate::RedisStore) failed, or the server refused
    /// the command.
    #[error(transparent)]
    Redis(#[from] redis::RedisError),
    /// The [`Source`](crate::Source) failed to list its rows or to build one.
    #[error("{0}")]
    Source(#[source] BoxError),
    /// The dispatch handler of [`Scheduler::run`](crate::Scheduler::run) failed; the tick was
    /// not committed and is delivered again.
    #[error("{0}")]
    Handler(#[source] BoxError),
}
