use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/nhost/report",
    namespace: "migrations", name: "getNHostReport", sdk: "getNHostReport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get NHost migration report",
    description: "/docs/references/migrations/migration-nhost-report.md",
    auth: &["Key", "Admin"], params: NHostReport, responses: &[ok!("migrationReport")],
    serve: Php,
);
