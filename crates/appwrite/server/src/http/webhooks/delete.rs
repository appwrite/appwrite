use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/webhooks/:webhookId",
    namespace: "webhooks", name: "deleteWebhook", sdk: "delete",
    scopes: &["webhooks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete webhook",
    description: "Delete a webhook by its unique ID. Once deleted, the webhook will no longer receive project events. ",
    auth: &["Admin", "Key"], content_type: "", params: ById, responses: &[(204, "none")],
    serve: Php,
);
