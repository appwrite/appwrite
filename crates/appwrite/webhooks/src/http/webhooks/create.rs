use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/webhooks",
    namespace: "webhooks", name: "createWebhook", sdk: "create",
    scopes: &["webhooks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create webhook",
    description: "Create a new webhook. Use this endpoint to configure a URL that will receive events from Appwrite when specific events occur.",
    auth: &["Admin", "Key"], params: Create, responses: &[(201, "webhook")],
    serve: Php,
);
