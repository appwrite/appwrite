use crate::http::project::inputs::Policy as PolicyId;
use crate::http::project::*;
use crate::model::{Policy, PolicyList};
use appwrite_core::database::collections;
use appwrite_core::platform::params::StaticQueryList;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Document;

params! { Params {
    queries: param!("queries", StaticQueryList(&collections::POLICIES, "PoliciesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: $id"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/policies",
    namespace: "project",
    name: "listPolicies", sdk: "listPolicies",
    scopes: &["policies.read","project.policies.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project policies",
    description: "Get a list of all project policies and their current configuration.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("policyList")],
    serve: Ready(action),
);

struct Id(String);

impl From<&Document> for Id {
    fn from(row: &Document) -> Self {
        Self(row.id().to_owned())
    }
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;
    let extra = ctx.policies();

    // Policies have different fields, so the queries see only their IDs.
    let rows = PolicyId::ids(extra)
        .iter()
        .map(|id| Document::from_pairs([("$id", (*id).into())]))
        .collect::<utopia_database::Result<_>>()?;
    let (page, total) = queries.find_page::<Id>(rows, total).await?;
    let policies = page
        .iter()
        .map(|id| Policy::new(&id.0, ctx.project(), extra).ok_or_else(|| Error::new(ErrorType::GeneralServerError)))
        .collect::<Result<_>>()?;

    Ok(ctx.ok(&PolicyList { total, policies }))
}
