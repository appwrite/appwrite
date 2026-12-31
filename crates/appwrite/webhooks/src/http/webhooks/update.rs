use crate::http::webhooks::*;

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/webhooks/:webhookId",
    namespace: "webhooks", aliases: &["/v1/projects/:projectId/webhooks/:webhookId"], name: "updateWebhook", sdk: "update",
    scopes: &["webhooks.write"], event: Some("webhooks.[webhookId].update"),
    audit: Some(Audit { event: "webhooks.update", resource: "webhook/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update webhook",
    description: "Update a webhook by its unique ID. Use this endpoint to update the URL, events, or status of an existing webhook.",
    auth: &["Admin", "Key"], params: Update, responses: &[ok!("webhook")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Update) -> Result<Reply> {
    let Update { webhook_id, name, url, events, enabled, tls, auth_username, auth_password, description } = params;
    let row = editable(ctx, &webhook_id).await?;
    let enabled = enabled.unwrap_or_else(|| row.boolean("enabled").unwrap_or(true));
    let verified = row.boolean("security").unwrap_or(false);
    let tls = tls.unwrap_or(verified);
    let username = auth_username.unwrap_or_else(|| row.string_or_empty("httpUser"));
    let mut changes = Document::from_pairs([
        ("name", Field::from(name.as_str())),
        ("events", documents::strings(&events)),
        ("url", Field::from(url.as_str())),
        ("security", Field::Bool(tls)),
        ("httpUser", Field::from(username.as_str())),
        ("enabled", Field::Bool(enabled)),
    ])?;
    let same_endpoint = url == row.string_or_empty("url") && (tls || !verified);
    if auth_password.is_some() || !same_endpoint {
        changes.put("httpPass", Field::from(auth_password.as_deref().unwrap_or_default()));
    }
    if enabled {
        changes.put("attempts", Field::Int(0));
    }
    if let Some(description) = description {
        changes.put("description", Field::from(description.as_str()));
    }
    let saved = save(ctx, row.id(), changes).await?;
    let model = finish(ctx, saved, None).await?;
    Ok(ctx.ok(&model))
}
