use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/nhost/report",
    namespace: "migrations", name: "getNHostReport", sdk: "getNHostReport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get NHost migration report",
    description: "/docs/references/migrations/migration-nhost-report.md",
    auth: &["Key", "Admin"], params: NHostReport, responses: &[ok!("migrationReport")],
    serve: Ready(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: NHostReport,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let NHostReport { resources, subdomain, region, admin_secret: _admin_secret, database, username, password, port } =
        params;
    let database_host = format!("{subdomain}.db.{region}.nhost.run");
    let db = report::Database { host: &database_host, name: &database, username: &username, password: &password, port };
    report::read(ctx, report::Source::NHost, None, db, &resources).await
}
