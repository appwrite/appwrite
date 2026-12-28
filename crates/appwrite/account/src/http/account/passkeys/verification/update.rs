use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::http::fields::Field::Credential;
use crate::{ACCOUNT, GROUPS_RECENT_SESSION};

params! { spec Params {
    param!("passkeyId", ProjectUid, "Passkey ID."),
    param!("credential", Credential, "Registration credential returned by the authenticator, in the JSON form produced by `PublicKeyCredential.toJSON()`."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

pub const ROUTE: Route = route!(
    PUT "/v1/account/passkeys/:passkeyId/verification",
    name: "updatePasskeyVerification",
    sdk: "updatePasskeyVerification",
    scopes: ACCOUNT,
    groups: GROUPS_RECENT_SESSION,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Update passkey verification",
    description: "Complete a passkey registration started with [Create passkey](/docs/references/cloud/client-web/account#createPasskey). Pass the JSON form of the credential returned by `navigator.credentials.create()`, for example `credential.toJSON()`. Each registration can be verified once; a failed attempt requires starting it again.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "passkey")],
    serve: Php
);
