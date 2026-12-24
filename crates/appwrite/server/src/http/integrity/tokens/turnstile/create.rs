use crate::http::integrity::*;

params! { spec Params {
    param!("token", Text(2048), "Token returned by the Turnstile widget."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/integrity/tokens/turnstile",
    namespace: "integrity", name: "createTurnstileToken", sdk: "createTurnstileToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Create Turnstile token",
    description: "Exchange a Cloudflare Turnstile token for an integrity token, when the request's web platform uses Turnstile. Pass the token the Turnstile widget returns. Appwrite checks it with Cloudflare, including that it was solved on the platform's hostname. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityToken")],
    serve: Php,
);
