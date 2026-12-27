use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/webhooks/:webhookId/secret",
    namespace: "webhooks", name: "updateWebhookSecret", sdk: "updateSecret",
    scopes: &["webhooks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update webhook secret key",
    description: "Update the webhook signing key. This endpoint can be used to regenerate the signing key used to sign and validate payload deliveries for a specific webhook.",
    auth: &["Admin", "Key"], params: Secret, responses: &[ok!("webhook")],
    serve: Php,
);
