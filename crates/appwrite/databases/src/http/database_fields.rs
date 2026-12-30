//! Shared SDK parameters for the four database APIs.

use crate::write::PermissionsParam;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{Error, Result};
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

#[derive(Clone, Copy)]
pub(super) enum Format {
    Email,
    Ip,
    Url,
}

pub(super) enum Field {
    DocumentOperations { example: Option<&'static str> },
    TransactionTtl,
    OptionalStrictFlag,
    DocumentQueries { example: bool },
    DocumentData,
    CreateDocumentId,
    CreateDocumentData(&'static str),
    CreateDocuments(&'static str),
    DocumentPermissions,
    DocumentBatch(&'static str),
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
            Self::RequiredFlag => json!({"validator":"Boolean","default":null,"loose":false}),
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

/// An optional boolean with a default that only `true` and `false` satisfy.
pub(super) struct Enabled;

impl Parameter for Enabled {
    fn metadata(&self) -> Value {
        Field::Enabled.metadata()
    }
}

impl Input for Enabled {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        let value = context.optional(name, json!(true), &utopia_validators::object::Boolean::STRICT)?;
        Ok(php_std::value::truthy(&value))
    }
}

/// [`Enabled`] without a default: `None` keeps the stored value.
pub(super) struct UpdateEnabled;

impl Parameter for UpdateEnabled {
    fn metadata(&self) -> Value {
        Field::UpdateEnabled.metadata()
    }
}

impl Input for UpdateEnabled {
    type Output = Option<bool>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<bool>> {
        use utopia_validators::object::{Boolean, Nullable};
        let value = context.optional(name, Value::Null, &Nullable(Boolean::STRICT))?;
        Ok((!value.is_null()).then(|| php_std::value::truthy(&value)))
    }
}

/// Whether a column is required.
pub(super) struct Required;

impl Parameter for Required {
    fn metadata(&self) -> Value {
        Field::RequiredFlag.metadata()
    }
}

impl Input for Required {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        let value = context.required(name, &utopia_validators::object::Boolean::STRICT)?;
        Ok(php_std::value::truthy(&value))
    }
}

/// The default of a text column, and whether it may be left out; an update sends one, if only `null`.
pub(super) struct TextDefault(pub bool);

impl Parameter for TextDefault {
    fn metadata(&self) -> Value {
        json!({
            "validator":"Text","min":0,"max":0,"default":null,"nullable":true,"optional":self.0,"example":"Hello World",
        })
    }
}

impl Input for TextDefault {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        use utopia_validators::object::{Nullable, Text};
        let value = sent(context, name, self.0, &Nullable(Text::with_min(0, 0)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// The value a column may leave out when `optional`, `null` then; otherwise it is sent, if only as `null`.
fn sent(
    context: &Context,
    name: &str,
    optional: bool,
    validator: &dyn utopia_validators::object::Validator,
) -> Result<Value> {
    if optional { context.optional(name, Value::Null, validator) } else { context.required(name, validator) }
}

/// A whole number, whether it may be left out, and an example.
pub(super) struct Int64(pub bool, pub &'static str);

impl Parameter for Int64 {
    fn metadata(&self) -> Value {
        json!({
            "validator":"Int64","default":null,"nullable":true,"optional":self.0,"example":self.1,
        })
    }
}

impl Input for Int64 {
    type Output = Option<php_std::value::Number>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<php_std::value::Number>> {
        use utopia_validators::object::{Integer, Nullable};
        let value = sent(context, name, self.0, &Nullable(Integer { loose: false, bits: 64, unsigned: false }))?;
        Ok(value.as_i64().map(php_std::value::Number::Int))
    }
}

/// [`Int64`] for a number with a fraction.
pub(super) struct Float64(pub bool, pub &'static str);

impl Parameter for Float64 {
    fn metadata(&self) -> Value {
        json!({
            "validator":"Float","default":null,"nullable":true,"optional":self.0,"example":self.1,
        })
    }
}

impl Input for Float64 {
    type Output = Option<php_std::value::Number>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<php_std::value::Number>> {
        use utopia_validators::object::{Float, Nullable};
        let value = sent(context, name, self.0, &Nullable(Float { loose: false }))?;
        Ok(value.as_f64().map(php_std::value::Number::Float))
    }
}

/// The default of a boolean column, and whether it may be left out.
pub(super) struct BooleanDefault(pub bool);

impl Parameter for BooleanDefault {
    fn metadata(&self) -> Value {
        json!({
            "validator":"Boolean","default":null,"loose":false,"nullable":true,"optional":self.0,
        })
    }
}

impl Input for BooleanDefault {
    type Output = utopia_database::Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<utopia_database::Value> {
        use utopia_validators::object::{Boolean, Nullable};
        let value = sent(context, name, self.0, &Nullable(Boolean::STRICT))?;
        Ok(if value.is_null() {
            utopia_database::Value::Null
        } else {
            utopia_database::Value::Bool(php_std::value::truthy(&value))
        })
    }
}

/// The default of a date column, within what the project's database holds, and whether it may be left out.
pub(super) struct DatetimeDefault(pub bool);

impl Parameter for DatetimeDefault {
    fn metadata(&self) -> Value {
        json!({
            "validator": "ProjectDatetime", "default": null, "optional":self.0, "nullable": true,
            "injections": ["dbForProject"], "example": "2020-10-15T06:38:00.000+00:00",
        })
    }
}

impl Input for DatetimeDefault {
    type Output = utopia_database::Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<utopia_database::Value> {
        use utopia_database::validator::datetime::Datetime;
        use utopia_validators::object::Nullable;
        let db = context.db()?;
        let limits = &db.profile().limits;
        let value = sent(
            context,
            name,
            self.0,
            &Nullable(Datetime::between(limits.min_date_time.clone(), limits.max_date_time.clone())),
        )?;
        Ok(value.as_str().map_or(utopia_database::Value::Null, utopia_database::Value::from))
    }
}

/// The default of a column with a format, and whether it may be left out.
pub(super) struct FormattedDefault(pub Format, pub bool);

impl Parameter for FormattedDefault {
    fn metadata(&self) -> Value {
        let (validator, example) = match self.0 {
            Format::Email => ("Email", "email@example.com"),
            Format::Ip => ("IP", "192.0.2.0"),
            Format::Url => ("URL", "https://example.com"),
        };
        json!({"validator": validator, "default": null, "optional": self.1, "nullable": true, "example": example})
    }
}

impl Input for FormattedDefault {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        use utopia_validators::object::{Ip, Nullable, Url};
        let value = match self.0 {
            Format::Email => sent(context, name, self.1, &Nullable(utopia_emails::EmailValidator::new(false))),
            Format::Ip => sent(context, name, self.1, &Nullable(Ip::default())),
            Format::Url => sent(context, name, self.1, &Nullable(Url::default())),
        }?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// The values of an enum column; `true` for one to create.
pub(super) struct EnumElements(pub bool);

impl Parameter for EnumElements {
    fn metadata(&self) -> Value {
        json!({
            "validator": "Text", "max": utopia_database::database::LENGTH_KEY, "arrayMax": LIMIT_ARRAY_PARAMS_SIZE,
            "default": if self.0 { json!([]) } else { Value::Null }, "example": r#"["active","inactive"]"#,
        })
    }
}

impl Input for EnumElements {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<String>> {
        use utopia_validators::object::{ArrayList, Text};
        let element = Text::new(utopia_database::database::LENGTH_KEY as usize);
        let elements = context.required(name, &ArrayList::new(element, LIMIT_ARRAY_PARAMS_SIZE))?;
        Ok(elements.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect())
    }
}

/// The default of an enum column, and whether it may be left out.
pub(super) struct EnumDefault(pub bool);

impl Parameter for EnumDefault {
    fn metadata(&self) -> Value {
        json!({
            "validator": "Text", "max": 0, "default": null, "optional": self.0, "nullable": true, "example": "active",
        })
    }
}

impl Input for EnumDefault {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        use utopia_validators::object::{Nullable, Text};
        let value = sent(context, name, self.0, &Nullable(Text::new(0)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// The type of a relationship.
pub(super) struct Relation;

impl Relation {
    fn values() -> [&'static str; 4] {
        use utopia_database::relationship::RelationshipType::{ManyToMany, ManyToOne, OneToMany, OneToOne};
        [OneToOne, ManyToOne, ManyToMany, OneToMany].map(|kind| kind.as_str())
    }
}

impl Parameter for Relation {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"WhiteList","values":Self::values(),"enum":{"name":"RelationshipType"}})
    }
}

impl Input for Relation {
    type Output = utopia_database::relationship::RelationshipType;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let kind = context.required(name, &utopia_validators::object::WhiteList::strict(&Self::values()))?;
        kind.as_str().and_then(Self::Output::try_from_value).ok_or_else(|| appwrite_core::Error::missing_param(name))
    }
}

/// What a delete does to the related rows, and whether the update may send `null`.
pub(super) struct OnDelete(pub bool);

fn delete_actions() -> [&'static str; 3] {
    use utopia_database::relationship::RelationshipDeleteAction::{Cascade, Restrict, SetNull};
    [Cascade, Restrict, SetNull].map(|action| action.as_str())
}

fn on_delete(default: Value, nullable: bool) -> Value {
    json!({
        "default":default,"validator":"WhiteList","values":delete_actions(),
        "enum":{"name":"RelationMutate"},"optional":true,"nullable":nullable,
    })
}

fn delete_action(
    context: &Context,
    name: &str,
    nullable: bool,
) -> Result<Option<utopia_database::relationship::RelationshipDeleteAction>> {
    use utopia_database::relationship::RelationshipDeleteAction;
    use utopia_validators::object::{Nullable, WhiteList};
    let actions = WhiteList::strict(&delete_actions());
    let action = if nullable {
        context.optional(name, Value::Null, &Nullable(actions))?
    } else {
        context.optional(name, Value::Null, &actions)?
    };
    Ok(action.as_str().and_then(RelationshipDeleteAction::try_from_value))
}

impl Parameter for OnDelete {
    fn metadata(&self) -> Value {
        on_delete(Value::Null, self.0)
    }
}

impl Input for OnDelete {
    type Output = Option<utopia_database::relationship::RelationshipDeleteAction>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        delete_action(context, name, self.0)
    }
}

/// [`OnDelete`] of a relationship to create.
pub(super) struct NewOnDelete;

impl Parameter for NewOnDelete {
    fn metadata(&self) -> Value {
        on_delete(json!("restrict"), false)
    }
}

impl Input for NewOnDelete {
    type Output = utopia_database::relationship::RelationshipDeleteAction;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let action =
            context.optional(name, Value::Null, &utopia_validators::object::WhiteList::strict(&delete_actions()))?;
        Ok(action.as_str().and_then(Self::Output::try_from_value).unwrap_or(Self::Output::Restrict))
    }
}

/// The size of a string column (`APP_DATABASE_ATTRIBUTE_STRING_MAX_LENGTH`).
pub(super) const STRING_SIZE: i64 = 1_073_741_824;
pub(super) const VARCHAR_SIZE: i64 = 16_381;

/// The characters a column holds, up to the most its type allows.
pub(super) struct Size(pub i64);

impl Parameter for Size {
    fn metadata(&self) -> Value {
        json!({"validator":"Range","min":1,"max":self.0,"default":null,"nullable":false,"optional":false})
    }
}

impl Input for Size {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let value = context.required(name, &utopia_validators::object::Range::new(1, self.0))?;
        Ok(utopia_validators::object::Range::value(&value).unwrap_or(self.0))
    }
}

/// [`Size`] an update may leave as it is.
pub(super) struct UpdateSize(pub i64);

impl Parameter for UpdateSize {
    fn metadata(&self) -> Value {
        json!({"validator":"Range","min":1,"max":self.0,"default":null,"nullable":true,"optional":true})
    }
}

impl Input for UpdateSize {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<i64>> {
        use utopia_validators::object::{Nullable, Range};
        let value = context.optional(name, Value::Null, &Nullable(Range::new(1, self.0)))?;
        Ok(Range::value(&value))
    }
}

pub(super) struct Description;

impl Parameter for Description {
    fn metadata(&self) -> Value {
        Field::Description.metadata()
    }
}

impl Input for Description {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        use utopia_validators::object::Text;
        Ok(context.optional_str(name, "", &Text::with_min(1024, 0))?.unwrap_or_default())
    }
}

pub(super) struct UpdateDescription;

impl Parameter for UpdateDescription {
    fn metadata(&self) -> Value {
        Field::UpdateDescription.metadata()
    }
}

impl Input for UpdateDescription {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        use utopia_validators::object::{Nullable, Text};
        let value = context.optional(name, Value::Null, &Nullable(Text::with_min(1024, 0)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// A name an update may leave out.
pub(super) struct UpdateName;

impl Parameter for UpdateName {
    fn metadata(&self) -> Value {
        Field::UpdateName { optional: true }.metadata()
    }
}

impl Input for UpdateName {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        let value = context.optional(name, Value::Null, &utopia_validators::object::Text::new(128))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// The name an update of DocumentsDB and VectorsDB cannot leave out.
pub(super) struct NewName;

impl Parameter for NewName {
    fn metadata(&self) -> Value {
        Field::UpdateName { optional: false }.metadata()
    }
}

impl Input for NewName {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &utopia_validators::object::Text::new(128))
    }
}

/// The dimension of a vector collection to create.
pub(super) struct Dimension;

impl Parameter for Dimension {
    fn metadata(&self) -> Value {
        Field::Dimension { optional: false }.metadata()
    }
}

impl Input for Dimension {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        Size(utopia_database::database::MAX_VECTOR_DIMENSIONS).read(context, name)
    }
}

/// The dimension an update may leave as it is.
pub(super) struct UpdateDimension;

impl Parameter for UpdateDimension {
    fn metadata(&self) -> Value {
        Field::Dimension { optional: true }.metadata()
    }
}

impl Input for UpdateDimension {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<i64>> {
        UpdateSize(utopia_database::database::MAX_VECTOR_DIMENSIONS).read(context, name)
    }
}

/// [`CollectionPermissions`] whose validator PHP does not wrap in `Nullable`.
pub(super) struct ProductPermissions;

impl Parameter for ProductPermissions {
    fn metadata(&self) -> Value {
        Field::CollectionPermissions { nullable: false }.metadata()
    }
}

impl Input for ProductPermissions {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        CollectionPermissions.read(context, name)
    }
}

/// The document or row security of a collection an update may leave as it is.
pub(super) struct UpdateSecurity;

impl Parameter for UpdateSecurity {
    fn metadata(&self) -> Value {
        Field::UpdateSecurity.metadata()
    }
}

impl Input for UpdateSecurity {
    type Output = Option<bool>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<bool>> {
        use utopia_validators::object::{Boolean, Nullable};
        let value = context.optional(name, Value::Null, &Nullable(Boolean::LOOSE))?;
        Ok((!value.is_null()).then(|| Boolean::to_php_bool(&value)))
    }
}

/// The permissions of a collection, aggregates (`write`) expanded into what they stand for
/// (`Permission::aggregate()`); `None` when the request has none.
pub(super) struct CollectionPermissions;

impl Parameter for CollectionPermissions {
    fn metadata(&self) -> Value {
        Field::CollectionPermissions { nullable: true }.metadata()
    }
}

impl Input for CollectionPermissions {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let validator = utopia_validators::object::Nullable(PermissionsParam::all());
        let permissions = context.optional(name, Value::Null, &validator)?;
        if permissions.is_null() {
            return Ok(None);
        }
        let permissions: Vec<&str> = php_std::value::array_values(&permissions).filter_map(Value::as_str).collect();
        Ok(Some(utopia_database::Permission::aggregate(&permissions, &PermissionType::ALL)?))
    }
}

/// The columns or indexes to create a collection with, as sent.
pub(super) struct SchemaDefinitions;

impl Parameter for SchemaDefinitions {
    fn metadata(&self) -> Value {
        Field::SchemaDefinitions.metadata()
    }
}

impl Input for SchemaDefinitions {
    type Output = Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        use utopia_validators::object::{ArrayList, json::Object};
        context.optional(name, json!([]), &ArrayList::new(Object::default(), LIMIT_ARRAY_PARAMS_SIZE))
    }
}

/// The type of an index to create, under the SDK's name for it.
pub(super) struct IndexKind(pub &'static str, pub &'static [IndexType]);

impl Parameter for IndexKind {
    fn metadata(&self) -> Value {
        Field::IndexType(self.0, self.1).metadata()
    }
}

impl Input for IndexKind {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let kinds: Vec<&str> = self.1.iter().map(|kind| kind.as_str()).collect();
        context.required_str(name, &utopia_validators::object::WhiteList::new(&kinds))
    }
}

/// A database key as a parameter or list item validator.
pub(super) struct ColumnKey(pub(super) utopia_database::validator::key::Key);

impl utopia_validators::object::Validator for ColumnKey {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|key| self.0.accepts(key.as_bytes()))
    }
}

/// `new Spatial($type)`, for coordinates: PHP's actions take no text here.
struct Coordinates(utopia_database::validator::spatial::Spatial);

impl utopia_validators::object::Validator for Coordinates {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        self.0.is_valid(&utopia_database::value::from_plain(php_std::Value::from_json(value)))
    }
}

/// The default of a spatial column.
pub(super) struct SpatialDefault(pub super::schema::spatial::Kind);

impl Parameter for SpatialDefault {
    fn metadata(&self) -> Value {
        json!({"validator":self.0.validator(),"default":null,"nullable":true,"optional":true})
    }
}

impl Input for SpatialDefault {
    type Output = utopia_database::Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        use utopia_database::validator::spatial::Spatial;
        let value =
            sent(context, name, true, &utopia_validators::object::Nullable(Coordinates(Spatial::new(self.0.name()))))?;
        // Spatial accepts WKT, but the action takes coordinate arrays only.
        if value.is_string() {
            return Err(Error::invalid_param(name, "Value must be an array of coordinates or null"));
        }
        Ok(utopia_database::value::from_plain(php_std::Value::from_json(&value)))
    }
}

/// The columns of an index to create.
pub(super) struct IndexColumns(pub &'static str);

impl Parameter for IndexColumns {
    fn metadata(&self) -> Value {
        Field::IndexAttributes { project: true, example: self.0 }.metadata()
    }
}

impl Input for IndexColumns {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<String>> {
        let key = ColumnKey(utopia_database::validator::key::Key::new(true, context.db()?.max_uid_length()));
        index_columns(context, name, key)
    }
}

fn index_columns(context: &mut Context, name: &str, key: ColumnKey) -> Result<Vec<String>> {
    let validator = utopia_validators::object::ArrayList::new(key, LIMIT_ARRAY_PARAMS_SIZE);
    let columns = context.required(name, &validator)?;
    Ok(columns.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect())
}

/// [`IndexColumns`] with keys of the default length, as VectorsDB takes them.
pub(super) struct ProductIndexColumns(pub &'static str);

impl Parameter for ProductIndexColumns {
    fn metadata(&self) -> Value {
        Field::IndexAttributes { project: false, example: self.0 }.metadata()
    }
}

impl Input for ProductIndexColumns {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<String>> {
        let key = ColumnKey(utopia_database::validator::key::Key::new(true, utopia_database::database::LENGTH_KEY));
        index_columns(context, name, key)
    }
}

/// The orders of an index to create, as sent.
pub(super) struct IndexOrders;

impl Parameter for IndexOrders {
    fn metadata(&self) -> Value {
        Field::IndexOrders.metadata()
    }
}

impl Input for IndexOrders {
    type Output = utopia_database::Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        use utopia_validators::object::{ArrayList, WhiteList};
        let validator = ArrayList::new(WhiteList::new(&["ASC", "DESC"]), LIMIT_ARRAY_PARAMS_SIZE);
        let orders = context.optional(name, json!([]), &validator)?;
        Ok(utopia_database::value::from_plain(php_std::Value::from_json(&orders)))
    }
}

/// The lengths of an index to create, as sent.
pub(super) struct IndexLengths;

impl Parameter for IndexLengths {
    fn metadata(&self) -> Value {
        Field::IndexLengths.metadata()
    }
}

impl Input for IndexLengths {
    type Output = utopia_database::Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        use utopia_validators::object::{ArrayList, Integer, Nullable};
        let validator = ArrayList::new(Nullable(Integer::default()), LIMIT_ARRAY_PARAMS_SIZE);
        let lengths = context.optional(name, json!([]), &validator)?;
        Ok(utopia_database::value::from_plain(php_std::Value::from_json(&lengths)))
    }
}

/// [`DocumentData`] as DocumentsDB and VectorsDB describe it: without an example.
pub(super) struct ProductData;

impl Parameter for ProductData {
    fn metadata(&self) -> Value {
        Field::DocumentData.metadata()
    }
}

impl Input for ProductData {
    type Output = <DocumentData as Input>::Output;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        DocumentData("").read(context, name)
    }
}

/// [`DocumentPermissions`] whose validator PHP does not wrap in `Nullable`.
pub(super) struct ProductDocumentPermissions;

impl Parameter for ProductDocumentPermissions {
    fn metadata(&self) -> Value {
        Field::DocumentPermissions.metadata()
    }
}

impl Input for ProductDocumentPermissions {
    type Output = <DocumentPermissions as Input>::Output;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        DocumentPermissions.read(context, name)
    }
}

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

/// The filters of a bulk write, as `Field` describes them.
pub(super) struct BulkQueries(pub Field);

impl Parameter for BulkQueries {
    fn metadata(&self) -> Value {
        self.0.metadata()
    }
}

impl Input for BulkQueries {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<String>> {
        use crate::http::databases::collections::documents::get::{QUERY_LENGTH, ReadQueries};
        ReadQueries(QUERY_LENGTH).read(context, name)
    }
}

/// The documents of a bulk upsert, at most as many as the plan takes.
pub struct DocumentBatch(pub &'static str);

impl Parameter for DocumentBatch {
    fn metadata(&self) -> Value {
        Field::DocumentBatch(self.0).metadata()
    }
}

impl Input for DocumentBatch {
    type Output = Vec<Value>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<Value>> {
        let limit = usize::try_from(context.database_batch_limit()).unwrap_or_default();
        let object = utopia_validators::object::json::Object::default();
        Ok(match context.required(name, &utopia_validators::object::ArrayList::new(object, limit))? {
            Value::Array(documents) => documents,
            Value::Object(documents) => documents.into_iter().map(|(_, document)| document).collect(),
            _ => Vec::new(),
        })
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
