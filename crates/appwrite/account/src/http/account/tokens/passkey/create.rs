use appwrite_core::params;
use appwrite_core::platform::{Labels, Limit, Part, Route};

use crate::SESSIONS_WRITE;

params! { spec Params {
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/passkey",
    name: "createPasskeyToken",
    sdk: "createPasskeyToken",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Create passkey token",
    description: "Start signing in with a passkey. No email or user ID is needed: pass the returned `publicKey` options to `navigator.credentials.get()` and the user picks one of their passkeys. Then call [Update passkey token](/docs/references/cloud/client-web/account#updatePasskeyToken) with the credential to receive a token, and exchange it with [Create session](/docs/references/cloud/client-web/account#createSession). The challenge expires after 5 minutes.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "passkeyChallenge")],
    serve: Php
);
