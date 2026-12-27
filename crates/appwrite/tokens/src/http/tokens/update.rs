use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/tokens/:tokenId",
    namespace: "tokens", name: "updateToken", sdk: "update",
    scopes: &["tokens.write"], event: Some("tokens.[tokenId].update"),
    audit: Some(Audit { event: "tokens.update", resource: "tokens/{response.$id}" }),
    groups: GROUPS, labels: WRITE,
    summary: "Update token",
    description: "Update a token by its unique ID. Use this endpoint to update a token's expiry date.",
    group: "tokens", auth: AUTH, params: Update, responses: &[ok!("resourceToken")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Update) -> Result<Reply> {
    let db = ctx.db()?;
    load(ctx, &db, &params.token_id).await?;
    let mut changes = Document::default();
    changes.put("expire", params.expire.as_deref().map_or(utopia_database::Value::Null, utopia_database::Value::from));
    ctx.commit();
    let token = db.update_document(COLLECTION, &params.token_id, changes).await?;
    ctx.event_param("tokenId", token.id());
    Ok(ctx.ok(&Token::render(ctx, &token)?))
}
