use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/webhooks",
    namespace: "webhooks", name: "listWebhooks", sdk: "list",
    scopes: &["webhooks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List webhooks",
    description: "Get a list of all webhooks belonging to the project. You can use the query params to filter your results.",
    auth: &["Admin", "Key"], params: List, responses: &[ok!("webhookList")],
    serve: Php,
);
