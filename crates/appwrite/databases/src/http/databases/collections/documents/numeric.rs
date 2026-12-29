//! Atomic changes shared by document attributes and row columns.

use std::sync::Arc;

use crate::http::database_fields::Field;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};
use php_std::value::Number;
use serde_json::Value as Json;
use utopia_database::database::Hook;
use utopia_database::validator::key::Key;
use utopia_database::value::{Ext, as_str, to_text};
use utopia_database::{Document, Kind, Value};
use utopia_http::Response;
use utopia_validators::object::{Nullable, Numeric};

use crate::metadata::{Graph, Metadata};
use crate::{Api, api, model, staging, write};

#[derive(Clone, Copy)]
pub(crate) enum Change {
    Increment,
    Decrement,
}

impl Change {
    fn bound(self) -> &'static str {
        match self {
            Self::Increment => "max",
            Self::Decrement => "min",
        }
    }

    /// The bound PHP names in the error, including the column's own format range.
    fn reached(self, collection: &Document, key: &str, requested: Option<Value>) -> String {
        let attributes = collection.documents("attributes").unwrap_or_default();
        let definition = attributes.iter().find(|a| a.get("key").and_then(as_str) == Some(key));
        let integer = matches!(
            definition.and_then(|a| a.get("type")).and_then(as_str),
            Some("integer" | "bigint" | "biginteger")
        );
        let column = match definition.and_then(|a| a.get("formatOptions")) {
            Some(Value::Array(options) | Value::Object(options)) => options.get_str(self.bound()),
            Some(Value::Ext(Ext::Document(options))) => options.get(self.bound()),
            _ => None,
        }
        .filter(|v| matches!(v, Value::Int(_) | Value::Float(_)));
        let requested = requested.map(|v| {
            if integer {
                let number = v.to_double();
                Value::Int(match self {
                    Self::Increment => number.floor(),
                    Self::Decrement => number.ceil(),
                } as i64)
            } else {
                v
            }
        });
        match (requested.as_ref(), column) {
            (Some(r), Some(c)) => {
                let tighter = match self {
                    Self::Increment => c.compare(r) < 0,
                    Self::Decrement => c.compare(r) > 0,
                };
                to_text(if tighter { c } else { r })
            }
            (Some(v), None) | (None, Some(v)) => to_text(v),
            _ => String::new(),
        }
    }
}

/// PHP coerces numeric strings at the int|float action boundary.
fn number(value: &Json) -> Value {
    match value.as_str().and_then(php_std::value::numeric_str) {
        Some(Number::Int(i)) => Value::Int(i),
        Some(Number::Float(f)) => Value::Float(f),
        None => Value::from_json(value),
    }
}

pub struct ProjectKey;

impl Parameter for ProjectKey {
    fn metadata(&self) -> Json {
        Field::ProjectKey.metadata()
    }
}

impl Input for ProjectKey {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.db()?;
        context.required_str(name, &Key::new(false, db.max_uid_length()))
    }
}

pub struct Delta;

impl Parameter for Delta {
    fn metadata(&self) -> Json {
        Field::AttributeValue.metadata()
    }
}

impl Input for Delta {
    type Output = Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        Ok(number(&context.optional(name, Json::from(1), &Numeric)?))
    }
}

pub struct Bound(pub &'static str);

impl Parameter for Bound {
    fn metadata(&self) -> Json {
        let mut field = Field::AttributeBound(self.0).metadata();
        field["nullable"] = Json::Bool(true);
        field
    }
}

impl Input for Bound {
    type Output = Option<Value>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Json::Null, &Nullable(Numeric))?;
        Ok((!value.is_null()).then(|| number(&value)))
    }
}

/// [`Bound`] whose validator PHP does not wrap in `Nullable`.
pub struct ProductBound(pub &'static str);

impl Parameter for ProductBound {
    fn metadata(&self) -> Json {
        Field::AttributeBound(self.0).metadata()
    }
}

impl Input for ProductBound {
    type Output = <Bound as Input>::Output;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Bound(self.0).read(context, name)
    }
}

pub(crate) struct Mutation {
    pub database_id: String,
    pub collection_id: String,
    pub document_id: String,
    pub key: String,
    pub value: Value,
    pub bound: Option<Value>,
    pub transaction_id: Option<String>,
}

pub(crate) async fn change(
    context: &mut ActionContext<'_>,
    api: Api,
    change: Change,
    mutation: Mutation,
) -> Result<Response> {
    let Mutation { database_id, collection_id, document_id, key, value, bound, transaction_id } = mutation;
    let db = context.db()?;
    let (param, label) = match api {
        Api::Collections | Api::Documents | Api::Vectors => ("attribute", "Attribute"),
        Api::Tables => ("column", "Column"),
    };
    let parents = write::checked_parents(context, api, &db, &database_id, &collection_id).await?;
    if let Some(id) = &transaction_id {
        let transaction = staging::transaction(context, &db, id).await?;
        // Numeric actions use the same error for a missing and a settled transaction.
        let invalid = || Error::with_message(ErrorType::GeneralBadRequest, "Invalid or non\u{2011}pending transaction");
        if transaction.is_empty() {
            return Err(invalid());
        }
        let max = staging::check(context, api, &transaction, id, 1, invalid)?;
        let action = match change {
            Change::Increment => "increment",
            Change::Decrement => "decrement",
        };
        let mut data = Document::default();
        data.put(param, Value::from(key.as_str()));
        data.put("value", value.clone());
        data.put(change.bound(), bound.unwrap_or(Value::Null));
        let log = staging::log(&parents, &transaction, Some(&document_id), action, data.into_array());
        staging::stage(context, &db, id, vec![log], max).await?;

        // PHP returns the requested delta. The row changes and publishes its event at commit.
        context.events().event = Some(String::new());
        let mut answer = staging::answer(api, &document_id, &collection_id, &database_id, &[]);
        answer.put(key.as_str(), value);
        return model::render_document(context.render(), api, answer);
    }
    let store = write::open_write_database(context, &parents.database).await?;
    let graph = Graph::load(&db, &parents, true).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    store.add_hook(Hook::decorator(metadata.clone()))?;

    let table = &parents.table;
    let nonpositive = value.to_double() <= 0.0;
    let mutation = async {
        match change {
            Change::Increment => {
                store.increase_document_attribute(table, &document_id, &key, value, bound.clone()).await
            }
            Change::Decrement => {
                store.decrease_document_attribute(table, &document_id, &key, value, bound.clone()).await
            }
        }
    };
    let commit = crate::readback::Commit::default();
    let slot = crate::readback::sample(context);
    let write = crate::receipt::record_with_commit(
        context,
        &parents,
        &store,
        mutation,
        |doc| Some(doc),
        Default::default(),
        commit.observer(context, slot.is_ok()),
    );
    let (result, snapshot) = if slot.is_ok() {
        utopia_database::database::readback::capture_update(write).await
    } else {
        (write.await, None)
    };
    let pick = |document, row| if api != Api::Tables { document } else { row };
    let mut document = match result {
        Ok(document) => document,
        Err(e) if e.is_a(Kind::Conflict) => {
            return Err(Error::new(pick(ErrorType::DocumentUpdateConflict, ErrorType::RowUpdateConflict)));
        }
        Err(e) if write::lost_lock(&e) => return Err(Error::contention(&e)),
        Err(e) if e.is_a(Kind::NotFound) || e.is_a(Kind::Authorization) => {
            // Read as the caller so an unreadable record also looks missing.
            if store.get_document(table, &document_id, Vec::new(), false).await?.is_empty() {
                return Err(api.not_found(&document_id));
            }
            if e.is_a(Kind::Authorization) {
                return Err(Error::with_message(ErrorType::UserUnauthorized, e.message().to_owned()));
            }
            return Err(Error::with_params(pick(ErrorType::AttributeNotFound, ErrorType::ColumnNotFound), &[&key]));
        }
        Err(e) if e.is_a(Kind::Limit) => {
            let reached = change.reached(&parents.collection, &key, bound);
            let limit = match change {
                Change::Increment => "maximum",
                Change::Decrement => "minimum",
            };
            return Err(Error::with_message(
                pick(ErrorType::AttributeLimitExceeded, ErrorType::ColumnLimitExceeded),
                format!("{label} \"{key}\" has reached the {limit} value of {reached}"),
            ));
        }
        Err(e) if e.is_a(Kind::Type) && !nonpositive => {
            return Err(Error::with_message(
                ErrorType::AttributeTypeInvalid,
                format!("{label} \"{key}\" is not a number"),
            ));
        }
        Err(e) if e.is_a(Kind::Type) || e.is_a(Kind::InvalidArgument) => {
            return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, e.message().to_owned()));
        }
        Err(e) => return Err(e.into()),
    };
    // PHP would change the value a second time.
    context.commit();
    if !api::trusted(context) {
        metadata.strip(&parents.table, &mut document);
    }
    document.put("$databaseId", Value::from(parents.database.id()));
    document.put(api.context_attribute(), Value::from(collection_id.as_str()));
    context.resource_metric(api.writes_metric(), 1, "database", parents.database.id(), &parents.database_sequence());
    let (mut response, payload) = model::render_written(context.render(), api, document)?;
    commit.schedule(&mut response, slot, snapshot.filter(|row| row.is_target(&parents.table, &document_id)));
    context.events().payload = Some(payload);
    context.events().sensitive = write::sensitive(&parents.collection);
    write::publish_event(context, &parents, &database_id, &document_id);
    Ok(response)
}
