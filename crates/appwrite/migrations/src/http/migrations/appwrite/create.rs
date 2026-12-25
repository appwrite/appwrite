use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/appwrite",
    namespace: "migrations", name: "createAppwriteMigration", sdk: "createAppwriteMigration",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Appwrite migration",
    description: "/docs/references/migrations/migration-appwrite.md",
    auth: &["Key", "Admin"], params: Appwrite, responses: &[(202, "migration")],
    serve: Php,
);
