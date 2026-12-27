use crate::http::webhooks::*;
use crate::model::{WEBHOOKS, Webhook};
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType};

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/webhooks/:webhookId",
    namespace: "webhooks", aliases: &["/v1/projects/:projectId/webhooks/:webhookId"], name: "deleteWebhook", sdk: "delete",
    scopes: &["webhooks.write"], event: Some("webhooks.[webhookId].delete"),
    audit: Some(Audit { event: "webhook.delete", resource: "webhook/{request.webhookId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete webhook",
    description: "Delete a webhook by its unique ID. Once deleted, the webhook will no longer receive project events. ",
    auth: &["Admin", "Key"], content_type: "", params: ById, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: ById) -> Result<Reply> {
    let ById { webhook_id } = params;

    let webhook = Webhook::load(ctx, &webhook_id).await?;

    let db = ctx.platform_db()?;
    ctx.commit();
    if !db.authorization().skip(db.delete_document(WEBHOOKS, &webhook.id)).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove document from DB"));
    }
    // The project document embeds its webhooks.
    db.authorization().skip(db.purge_cached_document("projects", &ctx.project().id)).await?;
    ctx.event_param("webhookId", webhook.id);

    Ok(ctx.no_content())
}
