use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/migrations/firebase/report",
    namespace: "migrations", name: "getFirebaseReport", sdk: "getFirebaseReport",
    scopes: &["migrations.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get Firebase migration report",
    description: "/docs/references/migrations/migration-firebase-report.md",
    auth: &["Key", "Admin"], params: Firebase, responses: &[ok!("migrationReport")],
    serve: Php,
);
