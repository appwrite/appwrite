use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/webhooks",
    namespace: "webhooks", aliases: &["/v1/projects/:projectId/webhooks"], name: "createWebhook", sdk: "create",
    scopes: &["webhooks.write"], event: Some("webhooks.[webhookId].create"),
    audit: Some(Audit { event: "webhook.create", resource: "webhook/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create webhook",
    description: "Create a new webhook. Use this endpoint to configure a URL that will receive events from Appwrite when specific events occur.",
    auth: &["Admin", "Key"], params: Create, responses: &[(201, "webhook")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Create) -> Result<Reply> {
    let Create { webhook_id, url, name, events, enabled, tls, auth_username, auth_password, secret, description } =
        params;
    let id = if webhook_id == "unique()" { appwrite_core::database::unique_id() } else { webhook_id };
    let key = signing_key(secret)?;
    let row = Document::from_pairs([
        ("$id", Field::from(id.as_str())),
        ("$permissions", documents::strings(&[])),
        ("projectInternalId", Field::from(ctx.project().sequence.as_str())),
        ("projectId", Field::from(ctx.project().id.as_str())),
        ("name", Field::from(name.as_str())),
        ("description", Field::from(description.as_str())),
        ("events", documents::strings(&events)),
        ("url", Field::from(url.as_str())),
        ("security", Field::Bool(tls)),
        ("httpUser", Field::from(auth_username.as_str())),
        ("httpPass", Field::from(auth_password.as_str())),
        ("signatureKey", Field::from(key.as_str())),
        ("enabled", Field::Bool(enabled)),
    ])?;
    let db = ctx.platform_db()?;
    ctx.commit();
    let saved = match db.authorization().skip(db.create_document(WEBHOOKS, row)).await {
        Err(error) if error.is_a(utopia_database::Kind::Duplicate) => {
            return Err(Error::new(ErrorType::WebhookAlreadyExists));
        }
        result => result?,
    };
    let model = finish(ctx, saved, Some(key)).await?;
    Ok(ctx.created(&model))
}
