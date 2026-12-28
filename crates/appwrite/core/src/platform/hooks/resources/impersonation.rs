//! The `impersonatorUser` and `targetUser` resources (PHP:
//! `app/init/resources/request.php`, `$context->set('impersonatorUser'`;
//! hooks.json `resource-impersonation`).

use utopia_database::Database;

use super::string_param;
use crate::Result;
use crate::auth::identity::impersonated;
use crate::platform::context::Context;

/// The user an impersonator names, as the request's target user.
pub(in crate::platform) async fn resolve(context: &mut Context, users_db: &Database) -> Result<()> {
    // A blocked actor keeps no capability, so the blocked check sees the actor.
    if let Some(user) = &context.user
        && user.impersonator == Some(true)
        && user.status != Some(false)
    {
        let pick = |header: &str, a: &str, b: &str| -> String {
            if let Some(h) = context.request.header(header) {
                return h.to_owned();
            }
            let pa = string_param(&context.request, a).unwrap_or_default();
            if !pa.is_empty() && pa != "0" {
                return pa;
            }
            string_param(&context.request, b).unwrap_or_default()
        };
        let by_id = pick("x-appwrite-impersonate-user-id", "impersonateuserid", "impersonateUserId");
        let by_email = pick("x-appwrite-impersonate-user-email", "impersonateemail", "impersonateEmail");
        let by_phone = pick("x-appwrite-impersonate-user-phone", "impersonatephone", "impersonatePhone");
        if let Some(target) = impersonated(users_db, &by_id, &by_email, &by_phone).await? {
            context.target_user = Some(target);
        }
    }
    Ok(())
}
