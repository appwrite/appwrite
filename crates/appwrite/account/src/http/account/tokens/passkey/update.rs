use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::SESSIONS_WRITE;
use crate::http::fields::Field::Credential;

params! { spec Params {
    param!("challengeId", ProjectUid, "Challenge ID returned by createPasskeyToken."),
    param!("credential", Credential, "Authentication credential returned by the authenticator, in the JSON form produced by `PublicKeyCredential.toJSON()`."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    PUT "/v1/account/tokens/passkey",
    name: "updatePasskeyToken",
    sdk: "updatePasskeyToken",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Update passkey token",
    description: "Complete a passkey sign-in started with [Create passkey token](/docs/references/cloud/client-web/account#createPasskeyToken). Pass the challenge ID and the JSON form of the credential returned by `navigator.credentials.get()`, for example `credential.toJSON()`. The returned token includes its secret and expires after 1 minute: exchange it for a session with [Create session](/docs/references/cloud/client-web/account#createSession). Passkeys require user verification, so the session also satisfies MFA. Each challenge can only be used once.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "tokenSecret")],
    serve: Php
);
