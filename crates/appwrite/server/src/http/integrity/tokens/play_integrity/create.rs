use crate::http::integrity::*;

params! { spec Params {} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/integrity/tokens/play-integrity",
    namespace: "integrity", name: "createPlayIntegrityToken", sdk: "createPlayIntegrityToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Create Play Integrity token",
    description: "Start a Play Integrity check, when the request's Android platform uses Play Integrity. Prepare a standard Play Integrity request with the returned `cloudProjectNumber`, request a token with the hex SHA-256 of `challenge` as its `requestHash`, then call [Update Play Integrity token](/docs/references/cloud/client-android/integrity#updatePlayIntegrityToken) with the challenge ID and the Play Integrity token to receive an integrity token. The challenge expires after 5 minutes and can be answered once.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityChallenge")],
    serve: Php,
);
