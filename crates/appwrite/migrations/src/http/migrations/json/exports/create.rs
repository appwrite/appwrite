use crate::http::migrations::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/migrations/json/exports",
    namespace: "migrations", name: "createJSONExport", sdk: "createJSONExport",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].create"),
    audit: Some(Audit { event: "migration.create", resource: "" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Export documents to JSON",
    description: "/docs/references/migrations/migration-json-export.md",
    auth: &["Key", "Admin"], params: JsonExport, responses: &[(202, "migration")],
    serve: Rust(action),
);

async fn action(
    ctx: &mut ActionContext<'_>,
    params: JsonExport,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    let JsonExport { database_id, collection_id, filename, columns, queries, notify } = params;
    export::create(
        ctx,
        "JSON",
        &database_id,
        &collection_id,
        &queries,
        json!({
            "bucketId":"default","filename":filename,"columns":columns,"queries":queries,"notify":notify
        }),
    )
    .await
}
