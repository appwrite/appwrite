use crate::http::webhooks::*;
use crate::model::{WEBHOOKS, Webhook, WebhookList, WebhookModel};
use appwrite_core::platform::{ActionContext, Reply};

pub const ROUTE: Route = route!(
    Method::GET, "/v1/webhooks",
    namespace: "webhooks", aliases: &["/v1/projects/:projectId/webhooks"], name: "listWebhooks", sdk: "list",
    scopes: &["webhooks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List webhooks",
    description: "Get a list of all webhooks belonging to the project. You can use the query params to filter your results.",
    auth: &["Admin", "Key"], params: List, responses: &[ok!("webhookList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: List) -> Result<Reply> {
    #[rustfmt::skip]
    let List {
        mut queries,
        total,
    } = params;

    let db = ctx.platform_db()?;
    let authorization = db.authorization();
    let project = ctx.project().sequence.as_str();

    queries.push(Webhook::owned_by(project));
    authorization
        .skip(queries.resolve_cursor::<Webhook>(&db, WEBHOOKS, "Webhook", |webhook| webhook.belongs_to(project)))
        .await?;

    let (rows, total) = authorization.skip(queries.find_page::<Webhook>(&db, WEBHOOKS, total)).await?;
    let render = ctx.render();
    let webhooks = rows.into_iter().map(|webhook| WebhookModel { secret: None, webhook, render }).collect();

    Ok(ctx.ok(&WebhookList { total, webhooks }))
}
