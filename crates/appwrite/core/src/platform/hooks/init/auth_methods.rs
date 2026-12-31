//! Authentication methods (PHP: `app/controllers/shared/api/auth.php`, the
//! `auth` group's init hook; hooks.json `auth-methods`).

use serde_json::Value;

use crate::Result;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::{Authentication, Group};

/// The `auth` group: the console refuses denied countries, and the project's
/// disabled authentication methods are refused to all but keys and
/// privileged users.
pub(in crate::platform) async fn auth_methods(context: &Context) -> Result<()> {
    if !context.route.has_group(Group::Auth) {
        return Ok(());
    }
    let denylist = &context.state.config.console_countries_denylist;
    if !denylist.is_empty() && context.project.is_console() {
        let country = context.geo().country_code(&context.ip).await.to_uppercase();
        if denylist.contains(&country) {
            return Err(Error::new(ErrorType::GeneralRegionAccessDenied));
        }
    }
    if context.is_key() || context.is_privileged() {
        return Ok(());
    }
    // `app/config/auth.php`: the method, its `auths` key, the default and
    // the message when it is off.
    let (key, default, name) = match context.route.labels().authentication {
        Some(Authentication::EmailPassword) => ("emailPassword", true, "Email / Password"),
        Some(Authentication::MagicUrl) => ("usersAuthMagicURL", true, "Magic URL"),
        Some(Authentication::Anonymous) => ("anonymous", true, "Anonymous"),
        Some(Authentication::Phone) => ("phone", true, "Phone"),
        Some(Authentication::Invites) => ("invites", true, "Invites"),
        Some(Authentication::Jwt) => ("JWT", true, "JWT"),
        Some(Authentication::EmailOtp) => ("emailOtp", true, "Email OTP"),
        Some(Authentication::Passkey) => ("passkey", false, "Passkey"),
        Some(Authentication::Qr) => ("qr", true, "QR code"),
        Some(Authentication::Ldap) => ("LDAP", false, "LDAP"),
        None => {
            return Err(Error::with_message(ErrorType::UserAuthMethodUnsupported, "Unsupported authentication route"));
        }
    };
    // PHP refuses `=== false`, and a passkey and LDAP `!== true`.
    let value = context.project.auths.get(key);
    let refused = if default { value == Some(&Value::Bool(false)) } else { value != Some(&Value::Bool(true)) };
    if refused {
        return Err(Error::with_message(
            ErrorType::UserAuthMethodUnsupported,
            format!("{name} authentication is disabled for this project"),
        ));
    }
    Ok(())
}
