use crate::http::integrity::*;

params! { spec Params {
    param!("challengeId", Uid, "Challenge ID returned by createPlayIntegrityToken."),
    param!("token", Text(16384), "Token returned by the Play Integrity API for the challenge."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/integrity/tokens/play-integrity",
    namespace: "integrity", name: "updatePlayIntegrityToken", sdk: "updatePlayIntegrityToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Update Play Integrity token",
    description: "Complete a Play Integrity check started with [Create Play Integrity token](/docs/references/cloud/client-android/integrity#createPlayIntegrityToken). Pass the challenge ID and the token from the Play Integrity API. Appwrite has Google decode it and requires the challenge's request hash, an app recognized by Google Play, the platform's package name, the device level the platform asks for, a token under 5 minutes old and, when the platform lists fingerprints, a matching signing certificate. Send the integrity token in the X-Appwrite-Integrity header until it expires, then start a new check. Each challenge can only be answered once.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityToken")],
    serve: Php,
);
