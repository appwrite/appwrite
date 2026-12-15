//! `PUT /v1/account/recovery`: `Modules/Account/Http/Account/Recovery/Update.php`.

use utopia_http::Response;
use utopia_validators::object::{AllOf, Text, Validator};

use appwrite_core::auth::proofs;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::{PasswordDictionary, PasswordStrength, uid};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::recovery::{reset, reset_response};
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone()];

pub const ROUTE: Route = route!(
    PUT "/v1/account/recovery",
    name: "updateRecovery",
    sdk: "updateRecovery",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].update",
    audit: audit("recovery.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `PUT /v1/account/recovery`: the emailed link's secret sets a new password.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let secret = context.required_str("secret", &Text::new(256))?;
    let password = new_password(context)?;
    let db = context.db()?;
    let profile = db.get_document("users", &user_id, Vec::new(), false).await?;
    // An unknown user answers like a wrong secret, so the route can't tell which accounts exist.
    if profile.is_empty() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    let Some(verified) = crate::base::token_verify_of(&profile, Some(proofs::TOKEN_TYPE_RECOVERY), &secret) else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let id = profile.id().to_owned();
    let token = reset(context, profile, verified, &password).await?;
    Ok(reset_response(context, &id, &token))
}

/// The `password` param: the project's strength and dictionary policies.
pub(crate) fn new_password(context: &mut Context) -> Result<String> {
    let state = context.state.clone();
    let validator = AllOf::new(vec![
        Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), false))
            as Box<dyn Validator + '_>,
        Box::new(PasswordDictionary {
            dictionary: &state.dictionary,
            enabled: context.project.auth_bool("passwordDictionary", false),
            allow_empty: false,
            deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
        }),
    ]);
    context.required_str("password", &validator)
}
