use crate::http::reviews::GROUPS;
use crate::model::{Repository, RepositoryList};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;

params! { Params {
    queries: param!("queries", QueryList(&collections::REVIEW_REPOSITORIES, "ReviewRepositoriesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: installationId, providerRepositoryId"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/repositories",
    namespace: "reviews", name: "listReviewRepositories", sdk: "listRepositories",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List repositories",
    description: "List the repositories the project reviews pull requests for. You can use the query params to filter your results.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewRepositoryList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        total,
    } = params;

    let project = ctx.project().sequence.as_str();
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let db = ctx.platform_db()?;
    let authorization = db.authorization();

    // The platform collection also holds repositories used by other services.
    queries.push(Query::equal("projectInternalId", [project]));
    queries.push(Query::equal("resourceType", [Repository::RESOURCE_TYPE]));
    authorization
        .skip(queries.resolve_cursor::<Repository>(&db, "repositories", "Repository", |row| row.belongs_to(project)))
        .await?;

    let (repositories, total) = authorization.skip(queries.find_page::<Repository>(&db, "repositories", total)).await?;

    Ok(ctx.ok(&RepositoryList { repositories, total }))
}
