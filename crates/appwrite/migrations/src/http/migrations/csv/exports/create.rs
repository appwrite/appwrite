use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/csv/exports",
    namespace: "migrations", name: "createCSVExport", sdk: "createCSVExport",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].create"),
    audit: Some(Audit { event: "migration.create", resource: "" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Export documents to CSV",
    description: "/docs/references/migrations/migration-csv-export.md",
    auth: &["Key", "Admin"], params: CsvExport, responses: &[(202, "migration")],
    serve: Rust(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: CsvExport,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let CsvExport {
        database_id,
        collection_id,
        filename,
        columns,
        queries,
        delimiter,
        enclosure,
        escape,
        header,
        notify,
    } = params;
    export::create(
        ctx,
        "CSV",
        &database_id,
        &collection_id,
        &queries,
        json!({
            "bucketId":"default","filename":filename,"columns":columns,"queries":queries,"delimiter":delimiter,
            "enclosure":enclosure,"escape":escape,"header":header,"notify":notify
        }),
    )
    .await
}
