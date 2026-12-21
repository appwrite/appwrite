use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/migrations/:migrationId",
    namespace: "migrations", name: "retryMigration", sdk: "retry",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update retry migration",
    description: "/docs/references/migrations/retry-migration.md",
    auth: &["Key", "Admin"], params: ById, responses: &[(202, "migration")],
    serve: Php,
);
