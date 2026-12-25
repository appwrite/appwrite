use crate::http::migrations::{GROUPS, redact_export_link};
use crate::model::Migration;
use appwrite_core::database::documents;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    migration_id: param!("migrationId", ProjectUid, "Migration unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/:migrationId",
    namespace: "migrations", name: "getMigration", sdk: "get",
    scopes: &["migrations.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get migration",
    description: "/docs/references/migrations/get-migration.md",
    auth: &["Key", "Admin"], params: Params, responses: &[ok!("migration")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let mut migration = documents::get::<Migration>(&db, "migrations", &params.migration_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::MigrationNotFound))?;

    redact_export_link(ctx, &mut migration);
    migration.render(ctx.render());

    Ok(ctx.ok(&migration))
}
