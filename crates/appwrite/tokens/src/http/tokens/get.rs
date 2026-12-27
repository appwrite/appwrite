use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/tokens/:tokenId",
    namespace: "tokens", name: "getToken", sdk: "get",
    scopes: &["tokens.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get token", description: "Get a token by its unique ID.",
    group: "tokens", auth: AUTH, params: ById, responses: &[ok!("resourceToken")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: ById) -> Result<Reply> {
    let db = ctx.db()?;
    let token = load(ctx, &db, &params.token_id).await?;
    Ok(ctx.ok(&Token::render(ctx, &token)?))
}
