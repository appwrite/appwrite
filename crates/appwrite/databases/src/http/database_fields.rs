//! Shared SDK parameters for the four database APIs.

use crate::write::PermissionsParam;
use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use serde_json::{Value, json};
use utopia_database::PermissionType;
use utopia_query::schema::IndexType;

pub(crate) fn transaction_examples() -> Value {
    json!({
        "commit": {"summary": "Commit the transaction", "value": {"commit": true}},
        "rollback": {"summary": "Roll back the transaction", "value": {"rollback": true}},
    })
}

/// An optional boolean flag that only `true` and `false` satisfy (`new Boolean()`).
pub(crate) struct StrictFlag;

impl Parameter for StrictFlag {
    fn metadata(&self) -> Value {
        Field::OptionalStrictFlag.metadata()
    }
}

impl appwrite_core::platform::params::Input for StrictFlag {
    type Output = bool;
    fn read(&self, context: &mut appwrite_core::platform::Context, name: &str) -> appwrite_core::Result<bool> {
        let value = context.optional(name, json!(false), &utopia_validators::object::Boolean::STRICT)?;
        Ok(php_std::value::truthy(&value))
    }
}

pub(super) enum Format {
    Email,
    Ip,
    Url,
}

pub(super) enum Field {
    DocumentOperations { example: Option<&'static str> },
    TransactionTtl,
    OptionalStrictFlag,
    Queries,
    DocumentQueries { example: bool },
    DocumentData,
    CreateDocumentId,
    CreateDocumentData(&'static str),
    CreateDocuments(&'static str),
    DocumentPermissions,
    DocumentBatch(&'static str),
    CollectionQueries,
    IndexQueries,
    IndexKey,
    IndexCreateKey,
    IndexType(&'static str, &'static [IndexType]),
    IndexAttributes { project: bool, example: &'static str },
    IndexOrders,
    IndexLengths,
    KeyWithEmptyDefault,
    AttributeValue,
    AttributeBound(&'static str),
    TransactionId,
    ProjectTransactionId,
    RowQueries,
    ReadQueries(usize),
    CacheTtl,
    ProjectKey,
    NewKey,
    RequiredFlag,
    BooleanDefault { optional: bool },
    RelationshipType,
    OnDelete { create: bool, nullable: bool },
    SpatialDefault(&'static str),
    TextDefault { optional: bool },
    StringSize { optional: bool },
    VarcharSize { optional: bool },
    FloatValue { optional: bool, example: &'static str },
    Int64Value { optional: bool, example: &'static str },
    DatetimeDefault { optional: bool },
    EnumElements { create: bool },
    EnumDefault { optional: bool },
    FormattedDefault { format: Format, optional: bool },
    ProjectCustomId,
    UpdateName { optional: bool },
    Enabled,
    UpdateEnabled,
    UpdateSecurity,
    CollectionPermissions { nullable: bool },
    Dimension { optional: bool },
    SchemaDefinitions,
    Description,
    UpdateDescription,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::DocumentOperations { example } => {
                let mut field = json!({"default": [], "validator": "DocumentOperations", "optional": true});
                if let Some(value) = example {
                    field["example"] = json!(value);
                }
                field
            }
            Self::TransactionTtl => {
                use crate::http::databases::transactions::create::{TTL_DEFAULT, TTL_MAX, TTL_MIN};
                json!({"default": TTL_DEFAULT, "validator": "Range", "min": TTL_MIN, "max": TTL_MAX, "optional": true})
            }
            Self::OptionalStrictFlag => {
                json!({"default": false, "validator": "Boolean", "loose": false, "optional": true})
            }
            Self::Queries => json!({"default": [], "validator": "Databases", "optional": true}),
            Self::DocumentQueries { example } => {
                let mut field = json!({
                    "default": [], "optional": true, "validator": "Text", "max": 4096,
                    "arrayMax": LIMIT_ARRAY_PARAMS_SIZE,
                });
                if *example {
                    field["example"] =
                        json!(r#"["{\"method\":\"equal\",\"attribute\":\"$id\",\"values\":[\"<DOCUMENT_ID>\"]}"]"#);
                }
                field
            }
            Self::DocumentData => json!({"default": [], "optional": true, "validator": "JSONObject"}),
            Self::CreateDocumentId => json!({"default": "", "optional": true, "validator": "CustomId"}),
            Self::CreateDocumentData(example) => {
                let mut field = Self::DocumentData.metadata();
                field["example"] = json!(example);
                field
            }
            Self::CreateDocuments(example) => {
                let mut field = Self::DocumentBatch(example).metadata();
                field["optional"] = json!(true);
                field
            }
            Self::DocumentPermissions => json!({
                "default": null, "optional": true, "validator": "Permissions", "max": LIMIT_ARRAY_PARAMS_SIZE,
                "allowed": crate::write::ALLOWED.map(|kind| kind.as_str()),
            }),
            Self::DocumentBatch(example) => json!({
                "default": [], "validator": "DocumentBatch", "injections": ["plan"], "example": example,
            }),
            Self::CollectionQueries => json!({"default": [], "validator": "Collections", "optional": true}),
            Self::IndexQueries => json!({"default": [], "validator": "Indexes", "optional": true}),
            Self::IndexCreateKey => json!({"default": null, "validator": "Key", "injections": ["dbForProject"]}),
            Self::IndexType(name, types) => json!({
                "default": null, "validator": "WhiteList", "enum": {"name": name},
                "values": types.iter().map(|kind| kind.as_str()).collect::<Vec<_>>(),
            }),
            Self::IndexAttributes { project, example } => {
                let mut field = json!({
                    "default": null, "validator": "IndexAttribute", "arrayMax": LIMIT_ARRAY_PARAMS_SIZE,
                    "example": example,
                });
                if *project {
                    field["injections"] = json!(["dbForProject"]);
                }
                field
            }
            Self::IndexOrders => json!({
                "default": [], "optional": true, "validator": "WhiteList", "values": ["ASC", "DESC"],
                "strict": false, "enum": {"name": "OrderBy"}, "arrayMax": LIMIT_ARRAY_PARAMS_SIZE,
            }),
            Self::IndexLengths => json!({
                "default": [], "optional": true, "validator": "IndexLength", "arrayMax": LIMIT_ARRAY_PARAMS_SIZE,
            }),
            Self::IndexKey => json!({"default": null, "validator": "Key"}),
            Self::AttributeValue => json!({"default": 1, "validator": "Numeric", "optional": true, "example": "1"}),
            Self::AttributeBound(example) => {
                json!({"default": null, "validator": "Numeric", "optional": true, "example": example})
            }
            Self::ProjectTransactionId => json!({
                "default":null,"validator":"UID","optional":true,"nullable":true,"injections":["dbForProject"]
            }),
            Self::ReadQueries(max) => json!({
                "default":[],"validator":"Text","max":max,"arrayMax":LIMIT_ARRAY_PARAMS_SIZE,"optional":true,
            }),
            Self::CacheTtl => json!({"default":0,"validator":"Range","min":0,"max":86_400,"optional":true}),
            Self::RowQueries => {
                let mut field = Self::DocumentQueries { example: false }.metadata();
                field["example"] =
                    json!(r#"["{\"method\":\"equal\",\"attribute\":\"$id\",\"values\":[\"<ROW_ID>\"]}"]"#);
                field
            }
            Self::TransactionId => json!({"default": null, "validator": "UID", "optional": true}),
            Self::KeyWithEmptyDefault => json!({"default": "", "validator": "Key"}),
            Self::FormattedDefault { format, optional } => {
                let (validator, example) = match format {
                    Format::Email => ("Email", "email@example.com"),
                    Format::Ip => ("IP", "192.0.2.0"),
                    Format::Url => ("URL", "https://example.com"),
                };
                json!({"validator": validator, "default": null, "optional": optional, "nullable": true, "example": example})
            }
            Self::DatetimeDefault { optional } => json!({
                "validator": "ProjectDatetime", "default": null, "optional": optional, "nullable": true,
                "injections": ["dbForProject"], "example": "2020-10-15T06:38:00.000+00:00",
            }),
            Self::EnumElements { create } => json!({
                "validator": "Text", "max": utopia_database::database::LENGTH_KEY, "arrayMax": LIMIT_ARRAY_PARAMS_SIZE,
                "default": if *create { json!([]) } else { Value::Null }, "example": r#"["active","inactive"]"#,
            }),
            Self::EnumDefault { optional } => json!({
                "validator": "Text", "max": 0, "default": null, "optional": optional, "nullable": true, "example": "active",
            }),
            Self::RequiredFlag => json!({"validator":"Boolean","default":null,"loose":false}),
            Self::FloatValue { optional, example } => json!({
                "validator":"Float","default":null,"nullable":true,"optional":optional,"example":example,
            }),
            Self::Int64Value { optional, example } => json!({
                "validator":"Int64","default":null,"nullable":true,"optional":optional,"example":example,
            }),
            Self::RelationshipType => {
                use utopia_database::relationship::RelationshipType::{ManyToMany, ManyToOne, OneToMany, OneToOne};
                let values = [OneToOne, ManyToOne, ManyToMany, OneToMany].map(|kind| kind.as_str());
                json!({"default":"","validator":"WhiteList","values":values,"enum":{"name":"RelationshipType"}})
            }
            Self::OnDelete { create, nullable } => {
                use utopia_database::relationship::RelationshipDeleteAction::{Cascade, Restrict, SetNull};
                let values = [Cascade, Restrict, SetNull].map(|action| action.as_str());
                json!({
                    "default":create.then_some(Restrict.as_str()),"validator":"WhiteList","values":values,
                    "enum":{"name":"RelationMutate"},"optional":true,"nullable":nullable,
                })
            }
            Self::SpatialDefault(kind) => json!({
                "validator":kind,"default":null,"nullable":true,"optional":true,
            }),
            Self::TextDefault { optional } => json!({
                "validator":"Text","min":0,"max":0,"default":null,"nullable":true,"optional":optional,"example":"Hello World",
            }),
            Self::StringSize { optional } | Self::VarcharSize { optional } => {
                let max = match self {
                    Self::StringSize { .. } => 1_073_741_824, // APP_DATABASE_ATTRIBUTE_STRING_MAX_LENGTH
                    _ => 16_381,
                };
                json!({"validator":"Range","min":1,"max":max,"default":null,"nullable":optional,"optional":optional})
            }
            Self::BooleanDefault { optional } => json!({
                "validator":"Boolean","default":null,"loose":false,"nullable":true,"optional":optional,
            }),
            Self::NewKey => json!({
                "validator":"Key","default":null,"optional":true,"nullable":true,"injections":["dbForProject"],
            }),
            Self::ProjectKey => json!({"default": "", "validator": "Key", "injections": ["dbForProject"]}),
            Self::ProjectCustomId => json!({"validator":"CustomId","default":"","injections":["dbForProject"]}),
            Self::UpdateName { optional } => json!({"validator":"Text","max":128,"default":null,"optional":optional}),
            Self::Enabled => json!({"validator":"Boolean","default":true,"optional":true,"loose":false}),
            Self::UpdateSecurity => {
                json!({"validator":"Boolean","default":null,"optional":true,"nullable":true,"loose":true})
            }
            Self::CollectionPermissions { nullable } => json!({
                "validator": "Permissions", "max": LIMIT_ARRAY_PARAMS_SIZE,
                // PHP also accepts the aggregate write permission on collections and tables.
                "allowed": PermissionType::ALL.into_iter().chain([PermissionType::Write]).map(PermissionType::as_str).collect::<Vec<_>>(),
                "default": null, "optional": true, "nullable": nullable,
            }),
            Self::SchemaDefinitions => json!({
                "validator": "JSONObject", "arrayMax": LIMIT_ARRAY_PARAMS_SIZE, "default": [], "optional": true,
            }),
            Self::Dimension { optional } => json!({
                "validator": "Range", "min": 1, "max": utopia_database::database::MAX_VECTOR_DIMENSIONS,
                "default": null, "optional": optional, "example": "4",
            }),
            Self::UpdateEnabled => {
                json!({"validator":"Boolean","default":null,"optional":true,"nullable":true,"loose":false})
            }
            Self::Description => json!({"validator":"Text","min":0,"max":1024,"default":"","optional":true}),
            Self::UpdateDescription => {
                json!({"validator":"Text","min":0,"max":1024,"default":null,"optional":true,"nullable":true})
            }
        }
    }
}

macro_rules! create_database_params {
    ($id:expr) => {
        appwrite_core::params! { spec Params {
            appwrite_core::param!("databaseId", $id, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
            appwrite_core::param!("name", appwrite_core::platform::params::RequiredText(128), "Database name. Max length: 128 chars."),
            appwrite_core::param!("enabled", $crate::http::database_fields::Field::Enabled, "Is the database enabled? When set to 'disabled', users cannot access the database but Server SDKs with an API key can still read and write to the database. No data is lost when this is toggled."),
            appwrite_core::param!("description", $crate::http::database_fields::Field::Description, "Optional description for the database."),
        } }
    };
}

macro_rules! update_database_params {
    ($id:expr, name_optional: $optional:literal) => {
        appwrite_core::params! { spec Params {
            appwrite_core::param!("databaseId", $id, "Database ID."),
            appwrite_core::param!("name", $crate::http::database_fields::Field::UpdateName { optional: $optional }, "Database name. Max length: 128 chars."),
            appwrite_core::param!("enabled", $crate::http::database_fields::Field::UpdateEnabled, "Is database enabled? When set to 'disabled', users cannot access the database but Server SDKs with an API key can still read and write to the database. No data is lost when this is toggled. By default, the current setting is kept."),
            appwrite_core::param!("description", $crate::http::database_fields::Field::UpdateDescription, "Optional description for the database."),
        } }
    };
}

pub(super) use {create_database_params, update_database_params};

macro_rules! list_database_params {
    () => {
        appwrite_core::params! { spec Params {
            appwrite_core::param!("queries", $crate::http::database_fields::Field::Queries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following columns: name"),
            appwrite_core::param!("search", appwrite_core::platform::params::Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
            appwrite_core::param!("total", appwrite_core::platform::params::Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
        } }
    };
}

pub(super) use list_database_params;

pub struct DocumentData(pub &'static str);

impl Parameter for DocumentData {
    fn metadata(&self) -> Value {
        Field::CreateDocumentData(self.0).metadata()
    }
}

impl Input for DocumentData {
    type Output = Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        context.optional(name, Value::Array(Vec::new()), &utopia_validators::object::json::Object::default())
    }
}

pub struct DocumentPermissions;

impl Parameter for DocumentPermissions {
    fn metadata(&self) -> Value {
        let mut field = Field::DocumentPermissions.metadata();
        field["nullable"] = Value::Bool(true);
        field
    }
}

impl Input for DocumentPermissions {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let permissions =
            context.optional(name, Value::Null, &utopia_validators::object::Nullable(PermissionsParam::new()))?;
        Ok(permissions.as_array().map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect()))
    }
}
