use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/supabase/report",
    namespace: "migrations", name: "getSupabaseReport", sdk: "getSupabaseReport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get Supabase migration report",
    description: "/docs/references/migrations/migration-supabase-report.md",
    auth: &["Key", "Admin"], params: SupabaseReport, responses: &[ok!("migrationReport")],
    serve: Php,
);
