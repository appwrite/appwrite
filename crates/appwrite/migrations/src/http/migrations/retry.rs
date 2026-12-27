use crate::http::migrations::*;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::Reply;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::datetime::Timestamp;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/migrations/:migrationId",
    namespace: "migrations", name: "retryMigration", sdk: "retry",
    scopes: &["migrations.write"], event: Some("migrations.[migrationId].retry"),
    audit: Some(Audit { event: "migration.retry", resource: "migrations/{request.migrationId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update retry migration",
    description: "/docs/references/migrations/retry-migration.md",
    auth: &["Key", "Admin"], params: ById, responses: &[(202, "migration")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: ById) -> Result<Reply> {
    let db = ctx.db()?;
    let row = db.get_document("migrations", &params.migration_id, Vec::new(), false).await?;
    if row.is_empty() {
        return Err(Error::new(ErrorType::MigrationNotFound));
    }
    let now = Timestamp::now().unix();
    let status = row.string_or_empty("status");
    let stalled = status == "processing" && row.datetime("$updatedAt").is_some_and(|t| t.unix() < now - 3600);
    if status != "failed" && !stalled {
        return Err(Error::with_message(ErrorType::MigrationInProgress, "Migration not failed yet"));
    }
    if matches!(row.get("credentials"), Some(utopia_database::Value::Bool(false))) {
        return Err(Error::new(ErrorType::GeneralServerError));
    }
    let family = row.string_or_empty("parentResourceType");
    let file = |name: &str| matches!(name, "CSV" | "JSON");
    let data = if file(&row.string_or_empty("destination")) {
        Some(grants::data_scopes(&family, true))
    } else if file(&row.string_or_empty("source")) {
        Some(grants::data_scopes(&family, false))
    } else {
        None
    };
    let resources = if data.is_none() { row.strings("resources") } else { Vec::new() };
    let grant = grants::authorize(ctx, &resources, data)?;
    let mut migration = php_std::Value::Array(row.plain_copy()).to_json();
    let mut options = match row.json("options") {
        Some(Value::Object(map)) => map,
        None | Some(Value::Null) => Default::default(),
        Some(Value::Array(items)) if items.is_empty() => Default::default(),
        _ => return Err(Error::new(ErrorType::GeneralServerError)),
    };
    let scopes = options.entry("scopes").or_insert(Value::Null);
    if let Some(grant) = grant {
        if let Value::Array(recorded) = scopes {
            recorded.retain(|scope| grant.iter().any(|allowed| scope.as_str() == Some(allowed.as_str())));
        } else {
            *scopes = json!(grant);
        }
    }
    migration["options"] = Value::Object(options);
    migration["status"] = json!("pending");
    migration["dateUpdated"] = json!(now);
    ctx.commit();
    source::enqueue(ctx, migration).await?;
    ctx.event_param("migrationId", row.id().to_owned());
    Ok(ctx.no_content())
}
