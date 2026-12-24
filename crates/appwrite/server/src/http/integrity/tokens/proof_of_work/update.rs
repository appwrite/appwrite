use crate::http::integrity::*;

params! { spec Params {
    param!("challengeId", Uid, "Challenge ID returned by createProofOfWorkToken."),
    param!("answer", Text(256), "Answer to the challenge: a string where the SHA-256 of the nonce, a colon and the answer starts with at least `difficulty` zero bits."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/integrity/tokens/proof-of-work",
    namespace: "integrity", name: "updateProofOfWorkToken", sdk: "updateProofOfWorkToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Update proof-of-work token",
    description: "Complete a proof-of-work check started with [Create proof-of-work token](/docs/references/cloud/client-web/integrity#createProofOfWorkToken). Pass the challenge ID and the answer to receive an integrity token. Send it in the X-Appwrite-Integrity header until it expires, then start a new check. Each challenge can only be answered once.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityToken")],
    serve: Php,
);
