//! The events routes dispatch (PHP: `src/Appwrite/Bus/Events`). PHP's also carry the project
//! they happened in: here it is the [`Context`](crate::platform::Context)'s.

use serde_json::Value;
use utopia_database::Document;

use super::Event;
use crate::database::documents::{Session, User};

/// A user's email address became verified: through a verification link or code, a sign-in that
/// proves it (magic URL, email OTP, password recovery), an accepted team invite, a provider
/// that attests it (OAuth2), including accounts created verified, or an admin.
///
/// Concurrent requests for the same user may each dispatch it, so listeners must tolerate
/// seeing it more than once.
pub struct EmailVerified {
    pub user: User,
}

impl Event for EmailVerified {}

/// An execution was deleted while it waited for its schedule: its worker must not store it.
pub struct ExecutionCancelled {
    /// The project as the execution's job carries it.
    pub project: Value,
    pub execution: Value,
}

impl Event for ExecutionCancelled {}

/// An execution ended: completed, failed or timed out.
pub struct ExecutionCompleted {
    /// The project as the execution's job carries it.
    pub project: Value,
    pub execution: Value,
    /// The specification it ran with, in MB.
    pub memory: i64,
    pub cpus: f64,
    /// The runtime it ran on, such as `node-22`.
    pub runtime: String,
}

impl Event for ExecutionCompleted {}

/// An execution was accepted and waits for its worker.
pub struct ExecutionScheduled {
    /// The project as the execution's job carries it.
    pub project: Value,
    pub execution: Value,
}

impl Event for ExecutionScheduled {}

/// A `rules` document was created.
pub struct RuleCreated {
    pub rule: Document,
}

impl Event for RuleCreated {}

/// A `rules` document was deleted.
pub struct RuleDeleted {
    pub rule: Document,
}

impl Event for RuleDeleted {}

/// A `rules` document was updated.
pub struct RuleUpdated {
    pub rule: Document,
}

impl Event for RuleUpdated {}

/// A user signed in.
pub struct SessionCreated {
    pub user: User,
    pub session: Session,
    /// The locale the request asked for.
    pub locale: String,
}

impl Event for SessionCreated {}
