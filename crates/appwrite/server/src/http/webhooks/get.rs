use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/webhooks/:webhookId",
    namespace: "webhooks", name: "getWebhook", sdk: "get",
    scopes: &["webhooks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get webhook",
    description: "Get a webhook by its unique ID. This endpoint returns details about a specific webhook configured for a project. ",
    auth: &["Admin", "Key"], params: ById, responses: &[ok!("webhook")],
    serve: Php,
);
