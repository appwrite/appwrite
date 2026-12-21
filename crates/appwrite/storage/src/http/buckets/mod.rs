//! Buckets (`Http/Buckets`).

use serde_json::Value as Json;
use utopia_database::validator::permissions::Permissions;
use utopia_database::{Document, PermissionType, Value};
use utopia_validators::object::{Input, Nullable, Type, Validator, Verdict};

use appwrite_core::Result;
use appwrite_core::platform::Context;

pub mod create;
pub mod delete;
pub mod files;
pub mod get;
pub mod list;
pub mod update;

/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
pub(super) const LIMIT_ARRAY_PARAMS_SIZE: usize = 100;

/// Supported compression algorithms (`Compression::NONE`, `GZIP`, `ZSTD`).
pub(super) const COMPRESSIONS: [&str; 3] = ["none", "gzip", "zstd"];

/// Default allowed permissions of `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE)`.
const ALL_PERMISSIONS: [PermissionType; 5] = [
    PermissionType::Read,
    PermissionType::Create,
    PermissionType::Update,
    PermissionType::Delete,
    PermissionType::Write,
];

/// Allowed permissions for `POST /v1/storage/buckets/:bucketId/files`.
const FILE_CREATE_PERMISSIONS: [PermissionType; 4] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write];

/// What `Permission::aggregate()` expands `write` into, and keeps (`Buckets/Create.php`, `Update.php`).
pub(super) const AGGREGATED_PERMISSIONS: [PermissionType; 4] =
    [PermissionType::Read, PermissionType::Create, PermissionType::Update, PermissionType::Delete];

/// `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, ...)` as an HTTP param validator.
pub(crate) struct PermissionsParam(Permissions);

impl PermissionsParam {
    /// Allows `read`, `create`, `update`, `delete`, and `write`.
    pub(crate) fn all() -> Self {
        Self(Permissions::new(LIMIT_ARRAY_PARAMS_SIZE as i64, &ALL_PERMISSIONS))
    }

    /// Allows `read`, `update`, `delete`, and `write` (file creation).
    pub(crate) fn file_create() -> Self {
        Self(Permissions::new(LIMIT_ARRAY_PARAMS_SIZE as i64, &FILE_CREATE_PERMISSIONS))
    }
}

impl Validator for PermissionsParam {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Json) -> bool {
        self.0.is_valid(&Value::from_json(value))
    }

    fn validate(&self, value: Input<'_>) -> std::result::Result<Verdict, utopia_validators::object::Error> {
        Ok(Verdict::of(match value {
            Input::Json(v) => self.is_valid(v),
            Input::Value(z) => z.try_to_json().is_some_and(|v| self.is_valid(&v)),
        }))
    }

    fn is_array(&self) -> bool {
        true
    }

    fn kind(&self) -> Type {
        Type::Array
    }
}

/// Reads an optional nullable permissions array parameter.
pub(crate) fn optional_permissions(context: &Context, validator: PermissionsParam) -> Result<Option<Vec<String>>> {
    match context.optional("permissions", Json::Null, &Nullable(validator))? {
        Json::Array(items) => Ok(Some(items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())),
        _ => Ok(None),
    }
}

/// Reads a boolean document attribute, returning `default` when absent or `null`.
pub(crate) fn bool_attr(doc: &Document, key: &str, default: bool) -> bool {
    match doc.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => v.truthy(),
    }
}

/// `empty($plan['fileSize']) ? (int) System::getEnv('_APP_STORAGE_LIMIT', 0) : $plan['fileSize'] * 1000 * 1000`.
pub(super) fn max_file_size_limit(context: &Context) -> i64 {
    let plan_file_size =
        context.state.hooks.plan(context).and_then(|plan| plan.get("fileSize").and_then(Json::as_i64)).unwrap_or(0);
    if plan_file_size == 0 {
        utopia_system::env("_APP_STORAGE_LIMIT").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0)
    } else {
        plan_file_size.saturating_mul(1_000_000)
    }
}
