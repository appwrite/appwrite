use super::{COLLECTION, organization};
use crate::http::*;
use crate::model::{Escalation, EscalationList};

params! { Params {
    queries: param!("queries", ListQueries(Init::Console, QueryList(&collections::ESCALATIONS, "EscalationsQueries")), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, repeat, search"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/escalations",
    namespace: "organization", name: "listEscalations", sdk: "listEscalations",
    scopes: &["escalations.read", "monitors.read"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "List escalations",
    description: "Get a list of your organization's escalations. Use `Query.search('search', term)` to search escalation IDs and names.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(200, "escalationList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;

    let team = organization(ctx).await?;
    let db = ctx.platform_db()?;
    let mut queries = queries.into_inner();
    queries.iter_mut().for_each(|query| chosen_ids(query, "escalationId"));
    queries.push(Query::equal("teamInternalId", [team.as_str()]));

    // The cursor carries the chosen ID.
    if let Some(id) = cursor_id(&queries)? {
        let cursor = stored(&db, COLLECTION, "teamInternalId", &team, &id)
            .await?
            .ok_or_else(|| cursor_not_found("Escalation", &id))?;
        set_cursor(&mut queries, cursor);
    }

    let (page, total) = db.authorization().skip(ctx.search(&db, COLLECTION, queries, total)).await?;
    let escalations = page.iter().map(Escalation::from).collect();

    Ok(ctx.ok(&EscalationList { total, escalations }))
}
