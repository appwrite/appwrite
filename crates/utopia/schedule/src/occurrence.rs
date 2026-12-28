//! One due run of a schedule.

use time::OffsetDateTime;

use crate::moment;

/// A single due run of a registered schedule.
///
/// ```
/// use time::macros::datetime;
/// use utopia_schedule::Occurrence;
///
/// let run = Occurrence::new("fn", datetime!(2026-08-18 03:01:00 UTC), "payload");
/// assert_eq!(run.key(), "fn@1787022060.000000");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence<P> {
    /// The schedule's id.
    pub id: String,
    /// When the run is due.
    pub due: OffsetDateTime,
    /// The schedule's payload.
    pub payload: P,
    /// The definition this run was selected against; see
    /// [`Scheduler::is_current`](crate::Scheduler::is_current).
    pub version: String,
}

impl<P> Occurrence<P> {
    /// A run of `id` due at `due`, with an empty version.
    pub fn new(id: impl Into<String>, due: OffsetDateTime, payload: P) -> Self {
        Self { id: id.into(), due, payload, version: String::new() }
    }

    /// The run, selected against `version`.
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    /// Stable identity of this run: the schedule and the moment it was due, as
    /// `id@seconds.micros`.
    ///
    /// Delivery is at-least-once, so a handover or a retried tick can hand the same run over
    /// twice. Deriving the downstream identity from this key (the row id, the message id, the
    /// job name) turns that second delivery into a conflict the consumer can ignore. It is the
    /// key `utopia-php/schedule` derives, so a duplicate across the two is absorbed as well.
    pub fn key(&self) -> String {
        format!("{}@{}", self.id, moment::text(self.due))
    }
}
