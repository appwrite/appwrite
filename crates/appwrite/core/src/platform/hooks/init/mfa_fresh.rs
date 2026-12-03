//! Recent MFA challenge (PHP: `app/controllers/shared/api/auth.php`, the
//! `mfaProtected` group's init hook; hooks.json `mfa-fresh`).

use crate::Result;
use crate::error::{Error, ErrorType};
use crate::platform::Group;
use crate::platform::context::Context;

/// The `mfaProtected` group: an MFA challenge completed within
/// `MFA_RECENT_DURATION`.
pub(in crate::platform) fn mfa_fresh(context: &Context) -> Result<()> {
    if !context.route.has_group(Group::MfaProtected) {
        return Ok(());
    }
    if !context.session.as_ref().is_some_and(|s| s.challenge_recent()) {
        return Err(Error::new(ErrorType::UserChallengeRequired));
    }
    Ok(())
}
