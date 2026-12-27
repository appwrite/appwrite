use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/tokens/:tokenId",
    namespace: "tokens", name: "deleteToken", sdk: "delete",
    scopes: &["tokens.write"], event: Some("tokens.[tokenId].delete"),
    audit: Some(Audit { event: "tokens.delete", resource: "token/{request.tokenId}" }),
    groups: GROUPS, labels: WRITE,
    summary: "Delete token", description: "Delete a token by its unique ID.",
    group: "tokens", auth: AUTH, content_type: "", params: ById, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: ById) -> Result<Reply> {
    let db = ctx.db()?;
    let token = load(ctx, &db, &params.token_id).await?;
    ctx.commit();
    db.delete_document(COLLECTION, &params.token_id).await?;
    ctx.event_param("tokenId", token.id());
    let payload = Token::render(ctx, &token)?;
    ctx.event_payload(&payload);
    Ok(ctx.no_content())
}
