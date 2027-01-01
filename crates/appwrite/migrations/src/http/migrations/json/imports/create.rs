use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/json/imports",
    namespace: "migrations", name: "createJSONImport", sdk: "createJSONImport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Import documents from a JSON",
    description: "/docs/references/migrations/migration-json-import.md",
    auth: &["Key", "Admin"], params: JsonImport, responses: &[(202, "migration")],
    serve: Php,
);
