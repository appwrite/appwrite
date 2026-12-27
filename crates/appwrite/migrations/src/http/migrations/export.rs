use super::{Field, grants, source};
use appwrite_core::database::{
    documents::{self, Attributes},
    unique_id,
};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context, Reply};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value, json};
use std::sync::Arc;
use utopia_database::adapter::Profile;
use utopia_database::validator::queries::documents::Documents;
use utopia_database::{Collection, Document, Query, Value as Attribute};
use utopia_validators::object::{ArrayList, Boolean, Text};

pub(super) struct Toggle(pub bool);
impl Parameter for Toggle {
    fn metadata(&self) -> Value {
        Field::Toggle(self.0).metadata()
    }
}
impl Input for Toggle {
    type Output = bool;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<bool> {
        Ok(Boolean::to_php_bool(&ctx.optional(name, self.0.into(), &Boolean::STRICT)?))
    }
}

pub(super) struct TextList(pub usize);
impl Parameter for TextList {
    fn metadata(&self) -> Value {
        Field::TextList(self.0).metadata()
    }
}
impl Input for TextList {
    type Output = Vec<String>;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<Self::Output> {
        let items = ctx.optional(name, json!([]), &ArrayList::new(Text::new(self.0), 0))?;
        let values = match items {
            Value::Array(values) => values,
            Value::Object(object) => object.into_values().collect(),
            _ => return Err(Error::new(ErrorType::GeneralArgumentInvalid)),
        };
        values
            .into_iter()
            .map(|value| value.as_str().map(str::to_owned).ok_or_else(|| Error::new(ErrorType::GeneralArgumentInvalid)))
            .collect()
    }
}

pub(super) async fn create(
    ctx: &mut ActionContext<'_>,
    destination: &str,
    database_id: &str,
    collection_id: &str,
    queries: &[String],
    mut options: Value,
) -> Result<Reply> {
    let parsed = Query::parse_queries(queries, false)?;
    let platform = ctx.platform_db()?;
    let bucket = platform.authorization().skip(platform.get_document("buckets", "default", Vec::new(), false)).await?;
    if bucket.is_empty() {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    let db = ctx.db()?;
    let auth = db.authorization();
    let database = auth.skip(db.get_document("databases", database_id, Vec::new(), false)).await?;
    if database.is_empty() {
        return Err(Error::new(ErrorType::DatabaseNotFound));
    }
    let name = format!("database_{}", database.sequence_text());
    let collection = auth.skip(db.get_document(&name, collection_id, Vec::new(), false)).await?;
    if collection.is_empty() {
        return Err(Error::new(ErrorType::CollectionNotFound));
    }
    let (family, resources): (&str, &[&str]) = match database.string_or_empty("type").as_str() {
        "legacy" | "tablesdb" => ("database", &["database", "table", "index", "column", "row"]),
        "documentsdb" => ("documentsdb", &["documentsdb", "collection", "index", "document"]),
        "vectorsdb" => ("vectorsdb", &["vectorsdb", "collection", "attribute", "index", "document"]),
        _ => return Err(Error::new(ErrorType::GeneralServerError)),
    };
    let schema = Collection::from_document(&collection)?;
    let p = db.profile();
    let defined = family == "database";
    let profile = Profile::new(
        p.limits,
        p.capabilities,
        p.features,
        p.shared_tables,
        p.migrating,
        Some(Arc::new(move || defined)),
    );
    let validator = Documents::new(schema.attributes()?, schema.indexes()?, &profile, db.max_query_values());
    if !validator.check(&parsed) {
        return Err(Error::with_message(ErrorType::GeneralQueryInvalid, validator.description()));
    }
    let scopes = grants::authorize(ctx, &[], Some(grants::data_scopes(family, true)))?;
    options["queries"] = json!(queries);
    options["userInternalId"] =
        json!(ctx.user().map(|user| user.sequence.as_str()).filter(|sequence| !sequence.is_empty()));
    options["scopes"] = json!(scopes);
    let row = Document::from_pairs([
        ("$id", Attribute::from(unique_id().as_str())),
        ("status", Attribute::from("pending")),
        ("stage", Attribute::from("init")),
        ("source", Attribute::from("Appwrite")),
        ("destination", Attribute::from(destination)),
        ("resources", Attribute::from_json(&json!(resources))),
        ("resourceId", Attribute::from(collection.id())),
        ("resourceInternalId", Attribute::from(collection.sequence_text().as_str())),
        ("resourceType", Attribute::from("collection")),
        ("parentResourceId", Attribute::from(database.id())),
        ("parentResourceInternalId", Attribute::from(database.sequence_text().as_str())),
        ("parentResourceType", Attribute::from(family)),
        ("statusCounters", Attribute::from("{}")),
        ("resourceData", Attribute::from("{}")),
        ("errors", documents::strings(&[])),
        ("options", Attribute::from_json(&options)),
    ])?;
    source::persist(ctx, row).await
}
