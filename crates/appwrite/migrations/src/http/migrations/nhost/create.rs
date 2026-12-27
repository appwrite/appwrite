use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/nhost",
    namespace: "migrations", name: "createNHostMigration", sdk: "createNHostMigration",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].create"),
    audit: Some(Audit { event: "migration.create", resource: "" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create NHost migration",
    description: "/docs/references/migrations/migration-nhost.md",
    auth: &["Key", "Admin"], params: NHost, responses: &[(202, "migration")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: NHost) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let NHost { resources, subdomain, region, admin_secret, database, username, password, port } = params;
    source::public(&format!("{subdomain}.db.{region}.nhost.run")).await?;
    source::create(
        ctx,
        "NHost",
        &resources,
        json!({
            "subdomain":subdomain,"region":region,"adminSecret":admin_secret,"database":database,
            "username":username,"password":password,"port":port,
        }),
        json!({}),
    )
    .await
}
