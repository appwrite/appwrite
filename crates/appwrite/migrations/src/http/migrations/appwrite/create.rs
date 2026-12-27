use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/appwrite",
    namespace: "migrations", name: "createAppwriteMigration", sdk: "createAppwriteMigration",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].create"),
    audit: Some(Audit { event: "migration.create", resource: "" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create Appwrite migration",
    description: "/docs/references/migrations/migration-appwrite.md",
    auth: &["Key", "Admin"], params: Appwrite, responses: &[(202, "migration")],
    serve: Rust(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: Appwrite,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let Appwrite { resources, endpoint, project_id, api_key, on_duplicate } = params;
    // PHP's `?: ''`: the host `0` is falsy too.
    let host = Some(source::host(&endpoint)).filter(|host| host != "0").unwrap_or_default();
    if !source::deployment(&host) {
        source::public(&host).await?;
    }
    source::create(
        ctx,
        "Appwrite",
        &resources,
        json!({"endpoint":endpoint,"projectId":project_id,"apiKey":api_key}),
        json!({"onDuplicate":on_duplicate}),
    )
    .await
}
