use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/:migrationId",
    namespace: "migrations", name: "getMigration", sdk: "get",
    scopes: &["migrations.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get migration",
    description: "/docs/references/migrations/get-migration.md",
    auth: &["Key", "Admin"], params: ById, responses: &[ok!("migration")],
    serve: Php,
);
