use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/migrations/:migrationId",
    namespace: "migrations", name: "deleteMigration", sdk: "delete",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete migration",
    description: "/docs/references/migrations/delete-migration.md",
    auth: &["Key", "Admin"], content_type: "", params: Delete, responses: &[(204, "none")],
    serve: Php,
);
