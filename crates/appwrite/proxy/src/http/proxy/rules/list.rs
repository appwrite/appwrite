use std::collections::HashMap;

use crate::http::proxy::{AUTH, GROUPS};
use crate::model::{Rule, RuleList, RuleRow, belongs_to_project};
use appwrite_core::database::collections;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::filters::{LIMIT_SUBQUERY, sub_query};
use appwrite_core::platform::params::{Bool, ExtendedQueries, Input, Parameter, QueryList, Text};
use appwrite_core::platform::{ActionContext, Context, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::value::list;
use utopia_database::{Database, Document, PermissionType, Query, Value};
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

const RECORDS_FILTER: &str = "subQueryRuleRecords";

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
    let cursor = queries.resolve_cursor::<RuleRow>(&db, "rules", "Rule", |row| belongs_to_project(&row.0, project));
    authorization.skip(db.skip_filters(Some(&[RECORDS_FILTER]), cursor)).await?;

    let page = ctx.search_page::<RuleRow>(&db, "rules", queries, total);
    let (mut rows, total) = authorization.skip(db.skip_filters(Some(&[RECORDS_FILTER]), page)).await?;
    if rows.iter().any(|row| !belongs_to_project(&row.0, project)) {
        return Err(Error::new(ErrorType::RuleNotFound));
    }
    load_records(&db, &mut rows).await?;
    let render = ctx.render();
    let attributes = ctx.rule_attributes();
    let mut rules = Vec::with_capacity(rows.len());
    for row in rows {
        rules.push(Rule::with_certificate(&db, &row.0, attributes).await?.render(render));
    }

    Ok(ctx.ok(&RuleList { total, rules }))
}

async fn load_records(db: &Database, rows: &mut [RuleRow]) -> Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let sequences: Vec<String> = rows.iter().map(|row| row.0.sequence_text()).collect();
    if sequences.len() <= db.max_query_values() as usize && sequences.iter().all(|sequence| !sequence.is_empty()) {
        let query = db.find(
            "ruleRecords",
            vec![Query::equal("ruleInternalId", sequences.as_slice()), Query::limit(LIMIT_SUBQUERY)],
            PermissionType::Read,
        );
        let records = db.authorization().skip(query).await?;
        if records.len() < LIMIT_SUBQUERY as usize {
            let mut by_rule: HashMap<String, Vec<Document>> = HashMap::new();
            for record in records {
                by_rule.entry(record.string_or_empty("ruleInternalId")).or_default().push(record);
            }
            for (row, sequence) in rows.iter_mut().zip(sequences) {
                let records = by_rule.remove(&sequence).unwrap_or_default();
                row.0.put("records", list(records.into_iter().map(Value::from)));
            }
            return Ok(());
        }
    }

    // A full batch may omit records, so keep the original limit for each rule.
    for row in rows {
        let records = sub_query(db, RECORDS_FILTER, &row.0).await?;
        row.0.put("records", records);
    }
    Ok(())
}
