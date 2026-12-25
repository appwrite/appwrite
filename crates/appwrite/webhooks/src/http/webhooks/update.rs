use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/webhooks/:webhookId",
    namespace: "webhooks", name: "updateWebhook", sdk: "update",
    scopes: &["webhooks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update webhook",
    description: "Update a webhook by its unique ID. Use this endpoint to update the URL, events, or status of an existing webhook.",
    auth: &["Admin", "Key"], params: Update, responses: &[ok!("webhook")],
    serve: Php,
);
