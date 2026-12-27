use crate::http::migrations::GROUPS;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use utopia_http::Method;

params! { Params {
    migration_id: param!("migrationId", ProjectUid, "Migration ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/migrations/:migrationId",
    namespace: "migrations", name: "deleteMigration", sdk: "delete",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].delete"),
    audit: Some(Audit { event: "migrationId.delete", resource: "migrations/{request.migrationId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete migration",
    description: "/docs/references/migrations/delete-migration.md",
    auth: &["Key", "Admin"], content_type: "", params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let migration = db.get_document("migrations", &params.migration_id, Vec::new(), false).await?;
    if migration.is_empty() {
        return Err(Error::new(ErrorType::MigrationNotFound));
    }

    ctx.commit();
    if !db.delete_document("migrations", migration.id()).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove migration from DB"));
    }

    ctx.event_param("migrationId", migration.id());

    Ok(ctx.no_content())
}
