use crate::http::integrity::*;

params! { spec Params {
    param!("token", Text(4096), "Token returned by reCAPTCHA."),
    param!("action", Action, "Action passed to `grecaptcha.execute()` for this token. Defaults to \"integrity\"."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/integrity/tokens/recaptcha",
    namespace: "integrity", name: "createRecaptchaToken", sdk: "createRecaptchaToken",
    scopes: &["public"], groups: GROUPS, labels: LABELS,
    summary: "Create reCAPTCHA token",
    description: "Exchange a Google reCAPTCHA v3 token for an integrity token, when the request's web platform uses reCAPTCHA. Pass the token from `grecaptcha.execute()` and the action you passed to it. Appwrite checks it with Google, including its score, that it was solved on the platform's hostname for that action, and that Google reports no error. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.",
    group: "tokens", auth: AUTH, params: Params, responses: &[(201, "integrityToken")],
    serve: Php,
);
