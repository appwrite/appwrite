use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/nhost",
    namespace: "migrations", name: "createNHostMigration", sdk: "createNHostMigration",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create NHost migration",
    description: "/docs/references/migrations/migration-nhost.md",
    auth: &["Key", "Admin"], params: NHost, responses: &[(202, "migration")],
    serve: Php,
);
