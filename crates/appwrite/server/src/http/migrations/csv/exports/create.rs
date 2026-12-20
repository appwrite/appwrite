use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/csv/exports",
    namespace: "migrations", name: "createCSVExport", sdk: "createCSVExport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Export documents to CSV",
    description: "/docs/references/migrations/migration-csv-export.md",
    auth: &["Key", "Admin"], params: CsvExport, responses: &[(202, "migration")],
    serve: Php,
);
