use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/json/exports",
    namespace: "migrations", name: "createJSONExport", sdk: "createJSONExport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Export documents to JSON",
    description: "/docs/references/migrations/migration-json-export.md",
    auth: &["Key", "Admin"], params: JsonExport, responses: &[(202, "migration")],
    serve: Php,
);
