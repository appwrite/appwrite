use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/appwrite/report",
    namespace: "migrations", name: "getAppwriteReport", sdk: "getAppwriteReport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get Appwrite migration report",
    description: "/docs/references/migrations/migration-appwrite-report.md",
    auth: &["Key", "Admin"], params: AppwriteReport, responses: &[ok!("migrationReport")],
    serve: Php,
);
