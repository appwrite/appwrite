use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/firebase",
    namespace: "migrations", name: "createFirebaseMigration", sdk: "createFirebaseMigration",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Firebase migration",
    description: "/docs/references/migrations/migration-firebase.md",
    auth: &["Key", "Admin"], params: Firebase, responses: &[(202, "migration")],
    serve: Php,
);
