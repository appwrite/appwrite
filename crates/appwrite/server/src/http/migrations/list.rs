use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations",
    namespace: "migrations", name: "listMigrations", sdk: "list",
    scopes: &["migrations.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List migrations",
    description: "/docs/references/migrations/list-migrations.md",
    auth: &["Key", "Admin"], params: List, responses: &[ok!("migrationList")],
    serve: Php,
);
