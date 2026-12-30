//! What tells the legacy Databases API from TablesDB, and the steps every read of a document
//! takes before it reads one (`Modules/Databases/Http/Databases/Action.php` and
//! `Http/Databases/Collections/Documents/Action.php`).

use appwrite_core::database::documents::sequence_text;
use appwrite_core::database::filters::lacks_format_options;
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::validator::uid::Uid;
use utopia_database::{Database, Document, Value};

/// The API a route belongs to. TablesDB's actions are the legacy ones under other names
/// (`Documents\Action::getContext()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    /// `/v1/databases`: collections of documents.
    Collections,
    /// `/v1/tablesdb`: tables of rows.
    Tables,
    /// `/v1/documentsdb`: collections of documents without a schema.
    Documents,
    /// `/v1/vectorsdb`: collections of embeddings with metadata.
    Vectors,
}

impl Api {
    /// `getCollectionsEventsContext()`: `collection` or `table`, the `$<context>Id` attribute.
    pub fn context(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "collection",
            Api::Tables => "table",
        }
    }

    /// `getDatabaseType()`: the type the API creates.
    pub fn database_type(self) -> &'static str {
        match self {
            Api::Collections => "legacy",
            Api::Tables => "tablesdb",
            Api::Documents => "documentsdb",
            Api::Vectors => "vectorsdb",
        }
    }

    /// `getAllowedDatabaseTypes()`: the types the API serves. TablesDB and the legacy API are one
    /// product under two names, the others serve their own alone.
    pub(crate) fn allowed_types(self) -> &'static [&'static str] {
        match self {
            Api::Collections | Api::Tables => &["legacy", "tablesdb"],
            Api::Documents => &["documentsdb"],
            Api::Vectors => &["vectorsdb"],
        }
    }

    /// Whether `database` is of a type the API serves (`isDatabaseTypeMismatch()`).
    pub(crate) fn serves(self, database: &Document) -> bool {
        matches!(database.get("type"), Some(Value::Str(kind)) if self.allowed_types().iter().any(|t| kind.as_bytes() == t.as_bytes()))
    }

    /// `getDatabasesOperationReadMetric()`.
    pub(crate) fn reads_metric(self) -> &'static str {
        match self {
            Api::Collections | Api::Tables => "databases.operations.reads",
            Api::Documents => "documentsdb.databases.operations.reads",
            Api::Vectors => "vectorsdb.databases.operations.reads",
        }
    }

    /// `getDatabasesOperationWriteMetric()`.
    pub(crate) fn writes_metric(self) -> &'static str {
        match self {
            Api::Collections | Api::Tables => "databases.operations.writes",
            Api::Documents => "documentsdb.databases.operations.writes",
            Api::Vectors => "vectorsdb.databases.operations.writes",
        }
    }

    /// `getContext()`: `document` or `row`.
    pub fn resource(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "document",
            Api::Tables => "row",
        }
    }

    /// The path param naming the collection (`getGroupId()`).
    pub fn group_param(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "collectionId",
            Api::Tables => "tableId",
        }
    }

    /// The path param naming the document (`getResourceId()`).
    pub fn resource_param(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "documentId",
            Api::Tables => "rowId",
        }
    }

    /// `$<context>Id`.
    pub fn context_attribute(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "$collectionId",
            Api::Tables => "$tableId",
        }
    }

    /// `getSDKGroup()`: the list model's key.
    pub fn sdk_group(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "documents",
            Api::Tables => "rows",
        }
    }

    /// `getParentNotFoundException()`.
    pub fn parent_not_found(self, id: &str) -> Error {
        let kind = match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::CollectionNotFound,
            Api::Tables => ErrorType::TableNotFound,
        };
        Error::with_params(kind, &[id])
    }

    /// `Collections\Action::getDuplicateException()`.
    pub fn already_exists(self, id: &str) -> Error {
        let kind = match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::CollectionAlreadyExists,
            Api::Tables => ErrorType::TableAlreadyExists,
        };
        Error::with_params(kind, &[id])
    }

    /// `getInvalidIndexException()`.
    pub fn index_invalid(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::IndexInvalid,
            Api::Tables => ErrorType::ColumnIndexInvalid,
        }
    }

    /// `Indexes\Action::getNotFoundException()`.
    pub fn index_not_found(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::IndexNotFound,
            Api::Tables => ErrorType::ColumnIndexNotFound,
        }
    }

    /// `Indexes\Action::getDuplicateException()`.
    pub fn index_exists(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::IndexAlreadyExists,
            Api::Tables => ErrorType::ColumnIndexAlreadyExists,
        }
    }

    /// `Indexes\Action::getLimitException()`.
    pub fn index_limit(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::IndexLimitExceeded,
            Api::Tables => ErrorType::ColumnIndexLimitExceeded,
        }
    }

    /// `Indexes\Action::getParentUnknownException()`.
    pub fn column_unknown(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeUnknown,
            Api::Tables => ErrorType::ColumnUnknown,
        }
    }

    /// `Indexes\Action::getParentNotAvailableException()`.
    pub fn column_not_available(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeNotAvailable,
            Api::Tables => ErrorType::ColumnNotAvailable,
        }
    }

    /// `Attributes\Action::getNotFoundException()`.
    pub fn column_not_found(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeNotFound,
            Api::Tables => ErrorType::ColumnNotFound,
        }
    }

    /// `getIndexDependencyException()`.
    pub fn index_dependency(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::IndexDependency,
            Api::Tables => ErrorType::ColumnIndexDependency,
        }
    }

    /// `getSpatialTypeNotSupportedException()`.
    pub fn spatial_type_unsupported(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeTypeNotSupported,
            Api::Tables => ErrorType::ColumnTypeNotSupported,
        }
    }

    /// `getColumnLimitException()`.
    pub fn column_limit(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeLimitExceeded,
            Api::Tables => ErrorType::ColumnLimitExceeded,
        }
    }

    /// `Attributes\Action::getDuplicateException()`.
    pub fn column_exists(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeAlreadyExists,
            Api::Tables => ErrorType::ColumnAlreadyExists,
        }
    }

    /// `getDefaultUnsupportedException()`.
    pub fn column_default_unsupported(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeDefaultUnsupported,
            Api::Tables => ErrorType::ColumnDefaultUnsupported,
        }
    }

    /// `getInvalidValueException()`.
    pub fn column_value_invalid(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeValueInvalid,
            Api::Tables => ErrorType::ColumnValueInvalid,
        }
    }

    /// `getTypeInvalidException()`.
    pub fn column_type_invalid(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeTypeInvalid,
            Api::Tables => ErrorType::ColumnTypeInvalid,
        }
    }

    /// `getInvalidResizeException()`.
    pub fn column_invalid_resize(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::AttributeInvalidResize,
            Api::Tables => ErrorType::ColumnInvalidResize,
        }
    }

    /// `getStructureException()`.
    pub fn structure_invalid(self) -> ErrorType {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::DocumentInvalidStructure,
            Api::Tables => ErrorType::RowInvalidStructure,
        }
    }

    /// `Attributes\Action::getContext()`: `attribute` or `column`.
    pub fn column(self) -> &'static str {
        match self {
            Api::Collections | Api::Documents | Api::Vectors => "attribute",
            Api::Tables => "column",
        }
    }

    /// `getNotFoundException()`.
    pub fn not_found(self, id: &str) -> Error {
        let kind = match self {
            Api::Collections | Api::Documents | Api::Vectors => ErrorType::DocumentNotFound,
            Api::Tables => ErrorType::RowNotFound,
        };
        Error::with_params(kind, &[id])
    }
}

/// `new UID($dbForProject->getMaxUidLength())`.
pub(crate) fn uid(db: &Database) -> Uid {
    Uid::new(db.max_uid_length())
}

/// The database and the collection a read names, as every document read finds them: the
/// database of a type the API serves, enabled unless the caller is a key or privileged, and its
/// collection, enabled on the same terms.
#[derive(Clone)]
pub(crate) struct Parents {
    pub database: Document,
    pub collection: Document,
    /// `database_<database sequence>_collection_<collection sequence>`: the collection's table.
    pub table: String,
}

impl Parents {
    /// The database's `$sequence`, as text.
    pub fn database_sequence(&self) -> String {
        sequence_text(&self.database)
    }

    /// Whether the collection has an attribute its database encrypts.
    pub fn has_encrypted(&self) -> bool {
        self.collection.documents("attributes").unwrap_or_default().iter().any(|attribute| {
            matches!(attribute.get("filters"), Some(Value::Array(filters))
                if filters.values().any(|filter| matches!(filter, Value::Str(name) if name.as_bytes() == b"encrypt")))
        })
    }

    /// Whether the collection has a relationship attribute (`hasRelationships()`).
    pub fn has_relationships(&self) -> bool {
        self.collection.documents("attributes").unwrap_or_default().iter().any(
            |attribute| matches!(attribute.get("type"), Some(Value::Str(kind)) if kind.as_bytes() == b"relationship"),
        )
    }
}

/// Database access shared by request hooks and typed actions. These helpers
/// must see the same caller and plan without reading request parameters.
pub(crate) trait Caller {
    fn project_id(&self) -> &str;
    fn trusted(&self) -> bool;
    fn shadow(&self) -> bool;
    fn authorization(&self) -> &utopia_database::Authorization;
    fn transaction_limit(&self) -> Option<i64>;
}

impl Caller for Context {
    fn project_id(&self) -> &str {
        &self.project.id
    }
    fn trusted(&self) -> bool {
        self.is_key() || self.is_privileged()
    }
    fn shadow(&self) -> bool {
        self.state.is_shadow()
    }
    fn authorization(&self) -> &utopia_database::Authorization {
        &self.authorization
    }
    fn transaction_limit(&self) -> Option<i64> {
        self.transaction_size_limit()
    }
}

impl Caller for ActionContext<'_> {
    fn project_id(&self) -> &str {
        &self.project().id
    }
    fn trusted(&self) -> bool {
        self.is_key() || self.is_privileged()
    }
    fn shadow(&self) -> bool {
        self.is_shadow()
    }
    fn authorization(&self) -> &utopia_database::Authorization {
        self.authorization()
    }
    fn transaction_limit(&self) -> Option<i64> {
        self.transaction_size_limit()
    }
}

/// The database named `database_id` (`getDocument('databases', $databaseId)` without
/// authorization), refused as not found when it is missing, of a type the API does not serve
/// (`isDatabaseTypeMismatch()`) or disabled for a caller that is neither a key nor privileged.
pub(crate) async fn database(context: &impl Caller, api: Api, db: &Database, database_id: &str) -> Result<Document> {
    let database = db.authorization().skip(db.get_document("databases", database_id, Vec::new(), false)).await?;
    if database.is_empty() || !api.serves(&database) || (!enabled(&database) && !trusted(context)) {
        return Err(Error::with_params(ErrorType::DatabaseNotFound, &[database_id]));
    }
    appwrite_core::platform::remember(context.project_id(), "databases", &database);
    Ok(database)
}

/// The collection `collection_id` of `database` (`getDocument('database_<sequence>', ...)`
/// without authorization), refused as not found when it is missing or disabled for a caller
/// that is neither a key nor privileged.
pub(crate) async fn collection(
    context: &impl Caller,
    api: Api,
    db: &Database,
    database: Document,
    collection_id: &str,
) -> Result<Parents> {
    load_collection(context, api, db, database, collection_id, true).await
}

/// Before rate limiting a decline must not purge a cached schema.
pub(crate) async fn load_collection(
    context: &impl Caller,
    api: Api,
    db: &Database,
    database: Document,
    collection_id: &str,
    repair: bool,
) -> Result<Parents> {
    let catalog = format!("database_{}", sequence_text(&database));
    let mut collection = db.authorization().skip(db.get_document(&catalog, collection_id, Vec::new(), false)).await?;
    // A collection Rust cached before `subQueryAttributes` set `elements`, `min` and `max` is
    // read again, so PHP is not served it from the cache. A shadow cannot purge, so leaves it.
    if repair
        && lacks_format_options(&collection)
        && !context.shadow()
        && db.purge_cached_document(&catalog, collection_id).await.is_ok()
    {
        collection = db.authorization().skip(db.get_document(&catalog, collection_id, Vec::new(), false)).await?;
    }
    if collection.is_empty() || (!enabled(&collection) && !trusted(context)) {
        return Err(api.parent_not_found(collection_id));
    }
    appwrite_core::platform::remember(context.project_id(), &catalog, &collection);
    let table = format!("{catalog}_collection_{}", sequence_text(&collection));
    Ok(Parents { database, collection, table })
}

/// `getAttribute('enabled', false)`, as PHP's `!` reads it.
fn enabled(document: &Document) -> bool {
    document.get("enabled").is_some_and(Value::truthy)
}

/// `$user->isKey($roles) || $user->isPrivileged($roles)`.
pub(crate) fn trusted(context: &impl Caller) -> bool {
    context.trusted()
}
