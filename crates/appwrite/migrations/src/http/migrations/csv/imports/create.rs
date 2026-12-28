use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/csv/imports",
    namespace: "migrations", aliases: &["/v1/migrations/csv"], name: "createCSVImport", sdk: "createCSVImport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Import documents from a CSV",
    description: "/docs/references/migrations/migration-csv-import.md",
    auth: &["Key", "Admin"], params: CsvImport, responses: &[(202, "migration")],
    serve: Php,
);
