use super::model::{Installation as Model, InstallationList};
use crate::http::vcs::*;
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::filters::LIMIT_SUBQUERY;
use appwrite_core::platform::params::QueryList;
use appwrite_core::platform::{ActionContext, Reply};
use utopia_database::{PermissionType, Query};

params! { Installations {
    queries: param!("queries", QueryList(&collections::INSTALLATIONS, "Installations"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: provider, organization"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    shared: param!("shared", Bool(false), "When set to true, lists GitHub organization installations of the other projects in this project's organization instead, which can be reused with the create installation endpoint."),
} }
pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/installations",
    namespace: "vcs",
    name: "listInstallations", sdk: "listInstallations",
    scopes: &["vcs.read"], groups: GROUPS, labels: super::LABELS,
    summary: "List installations",
    description: "/docs/references/vcs/list-installations.md",
    group: "installations", auth: &["Admin"],
    params: Installations, responses: &[ok!("installationList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Installations) -> Result<Reply> {
    let platform = ctx.platform_db()?;
    let mut queries = params.queries;
    let project = ctx.project();
    if params.shared {
        let roles = super::roles(ctx);
        let mut projects = Vec::new();
        let mut cursor = None;
        loop {
            let mut filters = vec![
                Query::equal("teamInternalId", [project.team_internal_id.as_str()]),
                Query::not_equal("$sequence", project.sequence.as_str()),
                Query::order_asc("$sequence", None),
                Query::limit(LIMIT_SUBQUERY),
            ];
            if let Some(last) = &cursor {
                filters.push(Query::cursor_after(last));
            }
            let mut page = platform.find("projects", filters, PermissionType::Read).await?;
            for sibling in &page {
                if super::readable(sibling, &roles)? {
                    projects.push(sibling.sequence_text());
                }
            }
            if page.len() < LIMIT_SUBQUERY as usize {
                break;
            }
            cursor = page.pop();
        }
        if projects.is_empty() {
            projects.push(String::new());
        }
        queries.push(Query::equal("provider", ["github"]));
        queries.push(Query::equal("personal", [false]));
        queries.push(Query::equal("projectInternalId", projects));
    } else {
        queries.push(Query::equal("projectInternalId", [project.sequence.as_str()]));
    }
    if params.search != "0" {
        queries.search(&params.search);
    }
    queries.resolve_cursor::<Model>(&platform, "installations", "Installation", |_| true).await?;
    let (installations, total) =
        ctx.search_platform_page::<Model>(&platform, "installations", queries, params.total).await?;
    Ok(ctx.ok(&InstallationList { total, installations }))
}
