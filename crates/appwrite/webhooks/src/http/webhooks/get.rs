use crate::http::webhooks::*;
use crate::model::{Webhook, WebhookModel};
use appwrite_core::platform::{ActionContext, Reply};

pub const ROUTE: Route = route!(
    Method::GET, "/v1/webhooks/:webhookId",
    namespace: "webhooks", aliases: &["/v1/projects/:projectId/webhooks/:webhookId"], name: "getWebhook", sdk: "get",
    scopes: &["webhooks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get webhook",
    description: "Get a webhook by its unique ID. This endpoint returns details about a specific webhook configured for a project. ",
    auth: &["Admin", "Key"], params: ById, responses: &[ok!("webhook")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: ById) -> Result<Reply> {
    let ById { webhook_id } = params;

    let webhook = Webhook::load(ctx, &webhook_id).await?;

    Ok(ctx.ok(&WebhookModel { secret: None, webhook, render: ctx.render() }))
}
