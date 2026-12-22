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

/// An execution ended: completed, failed or timed out.
pub struct ExecutionCompleted {
    /// The project as the execution's job carries it.
    pub project: Value,
    pub execution: Value,
    /// The specification it ran with, in MB.
    pub memory: i64,
    pub cpus: f64,
}

/// An execution was accepted and waits for its worker.
pub struct ExecutionScheduled {
    /// The project as the execution's job carries it.
    pub project: Value,
    pub execution: Value,
}

/// A `rules` document was created.
pub struct RuleCreated {
    pub rule: Document,
}

/// A `rules` document was deleted.
pub struct RuleDeleted {
    pub rule: Document,
}

/// A `rules` document was updated.
pub struct RuleUpdated {
    pub rule: Document,
}

/// A user signed in.
pub struct SessionCreated {
    pub user: User,
    pub session: Session,
    /// The locale the request asked for.
    pub locale: String,
}

impl EmailVerified {
    pub const NAME: &str = r"Appwrite\Bus\Events\EmailVerified";
}

impl ExecutionCompleted {
    pub const NAME: &str = r"Appwrite\Bus\Events\ExecutionCompleted";
}

impl ExecutionScheduled {
    pub const NAME: &str = r"Appwrite\Bus\Events\ExecutionScheduled";
}

impl RuleCreated {
    pub const NAME: &str = r"Appwrite\Bus\Events\RuleCreated";
}

impl RuleDeleted {
    pub const NAME: &str = r"Appwrite\Bus\Events\RuleDeleted";
}

impl RuleUpdated {
    pub const NAME: &str = r"Appwrite\Bus\Events\RuleUpdated";
}

impl SessionCreated {
    pub const NAME: &str = r"Appwrite\Bus\Events\SessionCreated";
}

impl Event for EmailVerified {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for ExecutionCompleted {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for ExecutionScheduled {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for RuleCreated {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for RuleDeleted {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for RuleUpdated {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for SessionCreated {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}
