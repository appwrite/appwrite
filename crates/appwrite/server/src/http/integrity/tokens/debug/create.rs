use crate::http::integrity::*;

params! { spec Params {
    param!("secret", Text(256), "Debug token secret."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/integrity/tokens/debug",
    namespace: "integrity", name: "createDebugToken", sdk: "createDebugToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Create debug token",
    description: "Exchange a debug token secret for an integrity token, on a simulator, an emulator or a CI runner that cannot pass its platform's check. Create the secret in the Console or with the project API. Works from any platform. Requests made with it are counted as debug, never as verified. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityToken")],
    serve: Php,
);
