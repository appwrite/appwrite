//! `POST /v1/account/tokens/passkey`: `Modules/Account/Http/Account/Tokens/Passkey/Create.php`.

use serde_json::json;
use utopia_http::Response;

use appwrite_core::database::unique_id;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, Result};

use crate::passkeys;
use crate::{GROUPS_AUTH, SESSIONS_WRITE};

params! { Params {
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/passkey",
    name: "createPasskeyToken",
    sdk: "createPasskeyToken",
    scopes: SESSIONS_WRITE,
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Passkey), ..Labels::NONE },
    dry_run: true,
    summary: "Create passkey token",
    description: "Start signing in with a passkey. No email or user ID is needed: pass the returned `publicKey` options to `navigator.credentials.get()` and the user picks one of their passkeys. Then call [Update passkey token](/docs/references/cloud/client-web/account#updatePasskeyToken) with the credential to receive a token, and exchange it with [Create session](/docs/references/cloud/client-web/account#createSession). The challenge expires after 5 minutes.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "passkeyChallenge")],
    serve: Rust(action)
);

/// `POST /v1/account/tokens/passkey`: the challenge of a sign-in, which belongs to no user until
/// a credential names one.
pub async fn action(context: &mut ActionContext<'_>, _: Params) -> Result<Response> {
    let ceremony = passkeys::start(context)?;
    let challenge = ceremony.authenticate().map_err(|error| Error::internal(error.to_string()))?;
    context.commit();
    let stored =
        passkeys::issue(context, &unique_id(), passkeys::AUTHENTICATION, &ceremony, &challenge, None, json!([]))
            .await?;
    Ok(passkeys::respond(context, &stored, "", challenge))
}
