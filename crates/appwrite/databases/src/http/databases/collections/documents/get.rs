//! `GET /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Get.php`, which TablesDB's
//! `getRow` extends ([`read`]).

use std::sync::Arc;

use serde_json::Value as Json;
use utopia_database::Query;
use utopia_database::database::Hook;
use utopia_http::{Method, Response};
use utopia_validators::object::{ArrayList, Nullable, Text, Validator};

use appwrite_core::platform::params::{Input, Parameter, ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Context, Labels, Route};
use appwrite_core::{Error, Result, ok, params};

use crate::api::{self};
use crate::http::database_fields::Field;
use crate::metadata::{Graph, Metadata};
use crate::related;
use crate::transaction::{self, Read, Staged};
use crate::unported::Unported;
use crate::write::Catalog;
use crate::{Api, DOCUMENTS_READ, GROUPS, LABELS, model};

/// `APP_LIMIT_ARRAY_ELEMENT_SIZE`.
pub(crate) const QUERY_LENGTH: usize = 4096;
/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
pub(crate) const QUERY_COUNT: usize = 100;

pub struct ReadQueries(pub usize);

impl Parameter for ReadQueries {
    fn metadata(&self) -> Json {
        Field::ReadQueries(self.0).metadata()
    }
}

impl Input for ReadQueries {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        read_queries(context, name, self.0)
    }
}

pub struct TransactionId;

impl Parameter for TransactionId {
    fn metadata(&self) -> Json {
        Field::ProjectTransactionId.metadata()
    }
}

impl Input for TransactionId {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let db = context.db()?;
        let value = context.optional(name, Json::Null, &Nullable(api::uid(&db)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// A `transactionId` checked by `new UID()`, as DocumentsDB and VectorsDB take it.
pub struct ProductTransactionId;

impl Parameter for ProductTransactionId {
    fn metadata(&self) -> Json {
        Field::TransactionId.metadata()
    }
}

impl Input for ProductTransactionId {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Json::Null, &appwrite_core::validators::uid())?;
        Ok(value.as_str().map(str::to_owned))
    }
}

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    document_id: param!("documentId", ProjectUid, "Document ID."),
    queries: param!("queries", ReadQueries(QUERY_LENGTH), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID to read uncommitted changes within the transaction."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "getDocument",
    sdk: "getDocument",
    scopes: DOCUMENTS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}", ..LABELS },
    summary: "Get document",
    description: "/docs/references/databases/get-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("document")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.getRow" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        document_id,
        queries,
        // A transaction reads the staged view of the document.
        transaction_id,
    } = params;

    read(context, Api::Collections, database_id, collection_id, document_id, queries, transaction_id).await
}

/// GET caps each query at APP_LIMIT_ARRAY_ELEMENT_SIZE. Queries/Create.php uses Text(0)
/// for POST, keeping the same query count limit.
///
/// The validator takes any PHP array, so a list arrives as a JSON array and an array with other
/// keys (`queries[1]=…&queries[0]=…`) as a JSON object, whose values are read in their order as
/// PHP's `foreach` reads them.
fn read_queries(context: &Context, name: &str, length: usize) -> Result<Vec<String>> {
    let validator = ArrayList::new(Text::new(length), QUERY_COUNT);
    let value = context.optional(name, Json::Array(Vec::new()), &validator)?;
    let items: Vec<&Json> = match &value {
        Json::Array(items) => items.iter().collect(),
        Json::Object(items) => items.values().collect(),
        _ => return Err(Error::invalid_param(name, &validator.description())),
    };
    Ok(items.into_iter().map(|item| php_std::value::to_string(item).unwrap_or_default()).collect())
}

/// `Documents\Get::action()`: the document `documentId` (`rowId`) of the collection, with
/// `$databaseId` and `$collectionId` (`$tableId`), metered in the database's reads.
pub(crate) async fn read(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: String,
    collection_id: String,
    document_id: String,
    queries: Vec<String>,
    transaction_id: Option<String>,
) -> Result<Response> {
    let db = context.db()?;
    let database = api::database(context, api, &db, &database_id).await?;
    let parents = api::collection(context, api, &db, database, &collection_id).await?;

    let queries = Query::parse_queries(&queries, false)?;
    if queries.iter().any(|query| query.method().is_join()) {
        return Err(context.refuse(Unported::Join));
    }
    if !api::trusted(context) {
        let mut catalog = Catalog::new(&db, &parents);
        let queries = queries.iter().map(|query| &**query).collect();
        related::check_queries(api, parents.collection.clone(), queries, &mut catalog).await?;
    }
    let selects = Query::group_by_type(&queries)?.selections;
    // A read within a transaction is served here when it names no queries and the collection
    // has no relationships (PHP's transaction read neither projects nor skips relationships
    // the way the plain read does), and only where the staged operations replay exactly.
    if transaction_id.is_some() && (!queries.is_empty() || parents.has_relationships()) {
        return Err(context.refuse(Unported::Transaction));
    }
    let Some(databases_db) = context.databases_db(&parents.database).await? else {
        return Err(context.refuse(Unported::DedicatedDatabase));
    };
    if let Some(transaction_id) = &transaction_id {
        let staged = match transaction::transaction(context, api, &db, transaction_id).await? {
            Some(transaction) => {
                transaction::replay(&transaction::logs(&db, &transaction).await?, &parents.table, &document_id)
            }
            None => Staged::None,
        };
        if matches!(staged, Staged::Unported) {
            return Err(context.refuse(Unported::Transaction));
        }
        let graph = Graph::load(&db, &parents, false).await?;
        let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
        databases_db.add_hook(Hook::decorator(metadata.clone()))?;
        let stored = if transaction::needs_stored(&staged) {
            databases_db.get_document(&parents.table, &document_id, Vec::new(), false).await?
        } else {
            utopia_database::Document::empty()
        };
        let mut document = match transaction::overlay(stored, staged) {
            Read::Found(document) => document,
            Read::Missing => return Err(api.not_found(&document_id)),
            Read::Unported => return Err(context.refuse(Unported::Transaction)),
        };
        // `stampTransactionRead()`.
        document.put("$databaseId", database_id.as_str().into());
        document.put(api.context_attribute(), collection_id.as_str().into());

        let reads = metadata.reads(&parents.table, [&document]);
        let database_sequence = parents.database_sequence();
        context.resource_metric(api.reads_metric(), reads, "database", parents.database.id(), &database_sequence);
        context.debug_operations(reads);
        return model::render_document(context.render(), api, document);
    }
    let graph = Graph::load(&db, &parents, !selects.is_empty()).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata.clone()))?;

    let read = databases_db.get_document(&parents.table, &document_id, queries, false);
    let document = if selects.is_empty() { databases_db.skip_relationships(read).await? } else { read.await? };
    if document.is_empty() {
        return Err(api.not_found(&document_id));
    }

    let reads = metadata.reads(&parents.table, [&document]);
    let database_sequence = parents.database_sequence();
    context.resource_metric(api.reads_metric(), reads, "database", parents.database.id(), &database_sequence);
    context.debug_operations(reads);
    model::render_document(context.render(), api, document)
}
