//! Recent sign-in (PHP: `app/controllers/shared/api/auth.php`, the
//! `recentSession` group's init hook; hooks.json `recent-session`).

use utopia_database::datetime::Timestamp;

use crate::Result;
use crate::error::{Error, ErrorType};
use crate::platform::Group;
use crate::platform::context::Context;

/// `SESSION_RECENT_DURATION`: a sign-in (or MFA challenge) stays recent this long.
const SESSION_RECENT: i64 = 600;

/// The `recentSession` group: a session created, or MFA-verified, within
/// `SESSION_RECENT_DURATION`. A caller without a session has no sign-in to go by and is
/// refused; the scope check has already refused guests.
pub(in crate::platform) fn recent_session(context: &Context) -> Result<()> {
    if !context.route.has_group(Group::RecentSession) {
        return Ok(());
    }
    let recent = Timestamp::now().add_seconds(-SESSION_RECENT);
    let fresh = context.session.as_ref().is_some_and(|session| {
        [session.created_at, session.mfa_updated_at].into_iter().flatten().any(|at| at >= recent)
    });
    if !fresh {
        return Err(Error::new(ErrorType::UserReauthenticationRequired));
    }
    Ok(())
}
