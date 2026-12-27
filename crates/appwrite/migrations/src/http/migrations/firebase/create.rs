use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/firebase",
    namespace: "migrations", name: "createFirebaseMigration", sdk: "createFirebaseMigration",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].create"),
    audit: Some(Audit { event: "migration.create", resource: "" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create Firebase migration",
    description: "/docs/references/migrations/migration-firebase.md",
    auth: &["Key", "Admin"], params: Firebase, responses: &[(202, "migration")],
    serve: Ready(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: Firebase,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let Firebase { resources, service_account } = params;
    let data = serde_json::from_str::<Value>(&service_account).unwrap_or_default();
    if ["project_id", "client_email", "private_key"].iter().any(|key| data[*key].is_null()) {
        return Err(appwrite_core::Error::with_message(
            appwrite_core::ErrorType::MigrationProviderError,
            "Invalid Service Account JSON",
        ));
    }
    source::create(ctx, "Firebase", &resources, json!({"serviceAccount":service_account}), json!({})).await
}
