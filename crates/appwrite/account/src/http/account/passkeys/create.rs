use appwrite_core::platform::params::Text;
use appwrite_core::platform::{Authentication, Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::http::fields::Field::PasskeyId;
use crate::{ACCOUNT, GROUPS_AUTH_RECENT_SESSION};

params! { spec Params {
    param!("passkeyId", PasskeyId, "Passkey ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Text(128, ""), "Passkey name, shown when listing passkeys. Max length: 128 chars."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/passkeys",
    name: "createPasskey",
    sdk: "createPasskey",
    scopes: ACCOUNT,
    groups: GROUPS_AUTH_RECENT_SESSION,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Passkey), ..Labels::NONE },
    summary: "Create passkey",
    description: "Start registering a passkey for the currently logged in user. The session must have signed in or completed an MFA challenge within the last 10 minutes. Pass the returned `publicKey` options to `navigator.credentials.create()`, then complete the registration with [Update passkey verification](/docs/references/cloud/client-web/account#updatePasskeyVerification). The passkey stays pending until verified, and the challenge expires after 5 minutes.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "passkeyChallenge")],
    serve: Php
);
