use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/webhooks/:webhookId/secret",
    namespace: "webhooks", aliases: &["/v1/projects/:projectId/webhooks/:webhookId/signature"], name: "updateWebhookSecret", sdk: "updateSecret",
    scopes: &["webhooks.write"], event: Some("webhooks.[webhookId].update"),
    audit: Some(Audit { event: "webhooks.update", resource: "webhook/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update webhook secret key",
    description: "Update the webhook signing key. This endpoint can be used to regenerate the signing key used to sign and validate payload deliveries for a specific webhook.",
    auth: &["Admin", "Key"], params: Secret, responses: &[ok!("webhook")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Secret) -> Result<Reply> {
    let Secret { webhook_id, secret } = params;
    let row = editable(ctx, &webhook_id).await?;
    let key = signing_key(secret)?;
    let changes = Document::from_pairs([("signatureKey", Field::from(key.as_str()))])?;
    let saved = save(ctx, row.id(), changes).await?;
    let model = finish(ctx, saved, Some(key)).await?;
    Ok(ctx.ok(&model))
}
