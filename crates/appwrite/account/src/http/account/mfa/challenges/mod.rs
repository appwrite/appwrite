//! The account's MFA challenges.

pub mod create;
pub mod update;

use serde_json::Value as Json;

use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

/// `Type::RECOVERY_CODE`.
pub(crate) const RECOVERY_CODE: &str = "recoveryCode";

/// Whether the project's `mfaFactors` policy allows `factor` (`Challenges/Create.php`,
/// `Challenges/Update.php`): custom challenges are off unless enabled, recovery codes always on.
pub(crate) fn check_enabled(context: &ActionContext<'_>, factor: &str) -> Result<()> {
    let policy = context.project().auth("mfaFactors");
    // `$mfaFactors[$key] ?? $default`, then PHP's truth of it.
    let flag = |key: &str, default: bool| match policy.and_then(|p| p.get(key)) {
        None | Some(Json::Null) => default,
        Some(value) => php_std::value::truthy(value),
    };
    let enabled = match factor {
        "totp" => flag("totp", true),
        "email" => flag("email", true),
        "phone" => flag("phone", true),
        "custom" => flag("custom", false),
        _ => true,
    };
    if !enabled {
        return Err(Error::with_message(
            ErrorType::UserAuthMethodUnsupported,
            "The requested factor is disabled by the MFA factors policy",
        ));
    }
    Ok(())
}
