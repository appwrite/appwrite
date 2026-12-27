use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/supabase",
    namespace: "migrations", name: "createSupabaseMigration", sdk: "createSupabaseMigration",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].create"),
    audit: Some(Audit { event: "migration.create", resource: "" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create Supabase migration",
    description: "/docs/references/migrations/migration-supabase.md",
    auth: &["Key", "Admin"], params: Supabase, responses: &[(202, "migration")],
    serve: Ready(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: Supabase,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let Supabase { resources, endpoint, api_key, database_host, username, password, port } = params;
    source::public(&source::host(&endpoint)).await?;
    source::public(&database_host).await?;
    source::create(ctx,"Supabase",&resources,json!({"endpoint":endpoint,"apiKey":api_key,"databaseHost":database_host,"username":username,"password":password,"port":port}),json!({})).await
}
