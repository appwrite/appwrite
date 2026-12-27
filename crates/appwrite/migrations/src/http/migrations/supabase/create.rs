use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/supabase",
    namespace: "migrations", name: "createSupabaseMigration", sdk: "createSupabaseMigration",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Supabase migration",
    description: "/docs/references/migrations/migration-supabase.md",
    auth: &["Key", "Admin"], params: Supabase, responses: &[(202, "migration")],
    serve: Php,
);
