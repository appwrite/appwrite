use mongodb::{
    Client, Database,
    bson::{Bson, DateTime, Document, doc},
    options::{ClientOptions, Collation, CollationStrength, ConnectionString},
};
use serde_json::Value;

pub(super) fn error(e: impl std::fmt::Display) -> String {
    format!("functions database: {e}")
}

pub(super) async fn connect(dsn: &str) -> Result<Database, String> {
    let mut connection = ConnectionString::parse(dsn).map_err(error)?;
    // PHP's Mongo client defaults to admin even when the DSN selects a data database.
    if let Some(credential) = connection.credential.as_mut() {
        credential.source.get_or_insert_with(|| "admin".into());
    }
    let options = ClientOptions::parse(connection).await.map_err(error)?;
    Client::with_options(options)
        .map_err(error)?
        .default_database()
        .ok_or_else(|| "missing MongoDB database name".into())
}

pub(super) fn uid_collation() -> Collation {
    Collation::builder().locale("en").strength(CollationStrength::Primary).build()
}

pub(super) fn scope(mut filter: Document, tenant: Option<&str>) -> Document {
    if let Some(sequence) = tenant {
        // PHP normalizes numeric tenant IDs to integers. Mongo-generated UUID sequences stay strings.
        let tenant = if sequence.bytes().all(|b| b.is_ascii_digit()) {
            sequence.parse::<i64>().map(Bson::Int64).unwrap_or_else(|_| sequence.into())
        } else {
            sequence.into()
        };
        filter.insert("_tenant", tenant);
    }
    filter
}

pub(super) async fn by_id(
    db: &Database,
    table: &str,
    id: &str,
    tenant: Option<&str>,
) -> Result<Option<Document>, String> {
    db.collection(table).find_one(scope(doc! { "_uid": id }, tenant)).collation(uid_collation()).await.map_err(error)
}

/// A field as text: strings as they are, numbers and object ids as PHP reads them.
pub(super) fn text(row: &Document, key: &str) -> String {
    match row.get(key) {
        Some(Bson::String(s)) => s.clone(),
        Some(Bson::Int64(v)) => v.to_string(),
        Some(Bson::Int32(v)) => v.to_string(),
        Some(Bson::ObjectId(oid)) => oid.to_hex(),
        _ => String::new(),
    }
}

pub(super) async fn update(db: &Database, table: &str, filter: Document, fields: Document) -> Result<(), String> {
    db.collection::<Document>(table)
        .update_one(filter, doc! { "$set": fields })
        .collation(uid_collation())
        .await
        .map_err(error)?;
    Ok(())
}

pub(super) fn date(sql: &str) -> Result<DateTime, String> {
    let date = utopia_database::datetime::format_tz(Some(sql)).ok_or_else(|| format!("invalid date '{sql}'"))?;
    DateTime::parse_rfc3339_str(date).map_err(error)
}

/// Translate Mongo storage fields into the same representation as PHP's queue snapshots.
pub(super) fn payload(mut row: Document) -> Result<Value, String> {
    for (stored, key) in
        [("_uid", "$id"), ("_id", "$sequence"), ("_permissions", "$permissions"), ("_createdAt", "$createdAt")]
    {
        if let Some(value) = row.remove(stored) {
            row.insert(key, value);
        }
    }
    for key in ["$createdAt", "accessedAt"] {
        if let Ok(date) = row.get_datetime(key) {
            row.insert(key, date.try_to_rfc3339_string().map_err(error)?);
        }
    }
    if let Ok(id) = row.get_object_id("$sequence") {
        row.insert("$sequence", id.to_hex());
    }
    serde_json::to_value(row).map_err(error)
}
