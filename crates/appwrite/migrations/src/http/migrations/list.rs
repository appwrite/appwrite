use crate::http::migrations::{GROUPS, redact_export_link};
use crate::model::{Migration, MigrationList};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, Input, Parameter, Queries, QueryList, StaticQueries, Text};
use appwrite_core::platform::{ActionContext, Context, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use serde_json::Value;
use utopia_http::Method;

const VALIDATOR: &str = "Migrations";

/// The list's queries, declared as the SDK specification has them.
pub struct MigrationQueries;

impl Parameter for MigrationQueries {
    fn metadata(&self) -> Value {
        StaticQueries(VALIDATOR).metadata()
    }
}

impl Input for MigrationQueries {
    type Output = Queries;

    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        QueryList(&collections::MIGRATIONS, VALIDATOR).read(context, name)
    }
}

params! { Params {
    queries: param!("queries", MigrationQueries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/databases#querying-documents). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: status, stage, source, destination, resources, resourceId, resourceInternalId, resourceType, parentResourceId, parentResourceInternalId, parentResourceType, destinationResourceId, destinationResourceInternalId, destinationResourceType, statusCounters, resourceData, errors"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations",
    namespace: "migrations", name: "listMigrations", sdk: "list",
    scopes: &["migrations.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List migrations",
    description: "/docs/references/migrations/list-migrations.md",
    auth: &["Key", "Admin"], params: Params, responses: &[ok!("migrationList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        search,
        total,
    } = params;

    let db = ctx.db()?;

    // PHP empty($search) also ignores the string "0".
    if search != "0" {
        queries.search(&search);
    }
    queries.resolve_cursor::<Migration>(&db, "migrations", "Migration", |_| true).await?;

    let (mut migrations, total) = ctx.search_page::<Migration>(&db, "migrations", queries, total).await?;
    let render = ctx.render();
    for migration in &mut migrations {
        redact_export_link(ctx, migration);
        migration.render(render);
    }

    Ok(ctx.ok(&MigrationList { total, migrations }))
}
