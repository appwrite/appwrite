//! Atomic changes shared by document attributes and row columns.

use std::sync::Arc;

use appwrite_core::platform::Context;
use appwrite_core::unported::refuse;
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
use crate::unported::Unported;
use crate::{Api, api, model, write};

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

pub(crate) async fn change(context: &mut Context, api: Api, change: Change) -> Result<Response> {
    write::transaction_param(context)?;
    let db = context.db()?;
    let uid = api::uid(&db);
    let database_id = context.required_str("databaseId", &uid)?;
    let collection_id = context.required_str(api.group_param(), &uid)?;
    let document_id = context.required_str(api.resource_param(), &uid)?;
    let (param, label) = match api {
        Api::Collections => ("attribute", "Attribute"),
        Api::Tables => ("column", "Column"),
    };
    let key = context.required_str(param, &Key::new(false, db.max_uid_length()))?;
    let value = number(&context.optional("value", Json::from(1), &Numeric)?);
    let bound = context.optional(change.bound(), Json::Null, &Nullable(Numeric))?;
    let bound = (!bound.is_null()).then(|| number(&bound));
    let transaction_id = context.optional("transactionId", Json::Null, &Nullable(uid))?;

    let database = api::database(context, &db, &database_id).await?;
    let parents = api::collection(context, api, &db, database, &collection_id).await?;
    if !transaction_id.is_null() {
        return Err(refuse(context, Unported::Transaction));
    }
    let Some(store) = context.databases_db(&parents.database).await? else {
        return Err(refuse(context, Unported::DedicatedDatabase));
    };
    let graph = Graph::load(&db, &parents, true).await?;
    store.add_hook(Hook::decorator(Arc::new(Metadata::new(&database_id, api.context_attribute(), graph))))?;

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
    let result = crate::receipt::record(context, &parents, &store, mutation, |doc| Some(doc)).await;
    let pick = |document, row| if api == Api::Collections { document } else { row };
    let mut document = match result {
        Ok(document) => document,
        Err(e) if e.is_a(Kind::Conflict) => {
            return Err(Error::new(pick(ErrorType::DocumentUpdateConflict, ErrorType::RowUpdateConflict)));
        }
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
    document.put("$databaseId", Value::from(parents.database.id()));
    document.put(api.context_attribute(), Value::from(collection_id.as_str()));
    context.resource_metric(write::METRIC_WRITES, 1, "database", parents.database.id(), &parents.database_sequence());
    let response = model::document(context, api, document.clone())?;
    context.events.payload = Some(model::payload(api, document));
    context.events.sensitive = write::sensitive(&parents.collection);
    write::event(context, &parents, &database_id, &document_id);
    Ok(response)
}
