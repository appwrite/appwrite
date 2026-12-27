use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/supabase/report",
    namespace: "migrations", name: "getSupabaseReport", sdk: "getSupabaseReport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get Supabase migration report",
    description: "/docs/references/migrations/migration-supabase-report.md",
    auth: &["Key", "Admin"], params: SupabaseReport, responses: &[ok!("migrationReport")],
    serve: Ready(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: SupabaseReport,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let SupabaseReport { resources, endpoint, api_key: _api_key, database_host, username, password, port } = params;
    let database = "postgres";
    let db = report::Database { host: &database_host, name: database, username: &username, password: &password, port };
    report::read(ctx, report::Source::Supabase, Some(&endpoint), db, &resources).await
}
