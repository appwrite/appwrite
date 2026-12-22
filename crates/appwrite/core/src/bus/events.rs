//! The events routes dispatch (PHP: `src/Appwrite/Bus/Events`). PHP's also carry the project
//! they happened in: here it is the [`Context`](crate::platform::Context)'s.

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

/// A `rules` document was created.
pub struct RuleCreated {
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

impl RuleCreated {
    pub const NAME: &str = r"Appwrite\Bus\Events\RuleCreated";
}

impl SessionCreated {
    pub const NAME: &str = r"Appwrite\Bus\Events\SessionCreated";
}

impl Event for EmailVerified {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for RuleCreated {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

impl Event for SessionCreated {
    fn name(&self) -> &'static str {
        Self::NAME
    }
}
