use crate::http::integrity::*;

params! { spec Params {} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/integrity/tokens/proof-of-work",
    namespace: "integrity", name: "createProofOfWorkToken", sdk: "createProofOfWorkToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Create proof-of-work token",
    description: "Start a proof-of-work check, when the request's web platform uses proof-of-work. Find an answer where the SHA-256 of the returned nonce, a colon and the answer starts with at least `difficulty` zero bits. Then call [Update proof-of-work token](/docs/references/cloud/client-web/integrity#updateProofOfWorkToken) with the challenge ID and the answer to receive an integrity token. The challenge expires after 2 minutes and can be answered once, from the client it was created for.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityChallenge")],
    serve: Php,
);
