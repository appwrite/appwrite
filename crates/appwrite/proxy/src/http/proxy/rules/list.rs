use crate::http::proxy::{AUTH, GROUPS};
use crate::model::{Rule, RuleList, RuleRow, belongs_to_project};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, ExtendedQueries, Input, Parameter, QueryList, Text};
use appwrite_core::platform::{ActionContext, Context, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;

pub struct DeprecatedSearch;

impl Parameter for DeprecatedSearch {
    fn metadata(&self) -> serde_json::Value {
        let mut metadata = Text(256, "").metadata();
        metadata["deprecated"] = true.into();
        metadata
    }
}

impl Input for DeprecatedSearch {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Text(256, "").read(context, name)
    }
}

params! { Params {
    queries: param!("queries", ExtendedQueries(QueryList(&collections::RULES, "Rules"), |hooks| hooks.rule_filters()), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/databases#querying-documents). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: domain, type, trigger, deploymentResourceType, deploymentResourceId, deploymentId, deploymentVcsProviderBranch"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    search: param!("search", DeprecatedSearch, "Search term to filter your list results. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/proxy/rules",
    namespace: "proxy", name: "listRules", sdk: "listRules",
    scopes: &["rules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List rules",
    description: "Get a list of all the proxy rules. You can use the query params to filter your results.",
    group: "rules", auth: AUTH, params: Params, responses: &[ok!("proxyRuleList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        queries,
        total,
        search,
    } = params;

    let project = ctx.project().sequence.as_str();
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let db = ctx.platform_db()?;
    let authorization = db.authorization();

    let mut queries = queries;
    // PHP empty($search) also ignores the string "0".
    if search != "0" {
        queries.search(&search);
    }
    queries.push(Query::equal("projectInternalId", [project]));
    authorization
        .skip(queries.resolve_cursor::<RuleRow>(&db, "rules", "Rule", |row| belongs_to_project(&row.0, project)))
        .await?;

    let (rows, total) = authorization.skip(ctx.search_page::<RuleRow>(&db, "rules", queries, total)).await?;
    let render = ctx.render();
    let attributes = ctx.rule_attributes();
    let mut rules = Vec::with_capacity(rows.len());
    for row in rows {
        if !belongs_to_project(&row.0, project) {
            return Err(Error::new(ErrorType::RuleNotFound));
        }
        rules.push(Rule::with_certificate(&db, &row.0, attributes).await?.render(render));
    }

    Ok(ctx.ok(&RuleList { rules, total }))
}
