//! Buckets (`Http/Buckets`).

use serde_json::Value as Json;
use utopia_database::validator::permissions::Permissions;
use utopia_database::{PermissionType, Value};
use utopia_validators::object::{Input, Type, Validator, Verdict};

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
const ALLOWED_PERMISSIONS: [PermissionType; 5] = [
    PermissionType::Read,
    PermissionType::Create,
    PermissionType::Update,
    PermissionType::Delete,
    PermissionType::Write,
];

/// What `Permission::aggregate()` expands `write` into, and keeps (`Buckets/Create.php`, `Update.php`).
pub(super) const AGGREGATED_PERMISSIONS: [PermissionType; 4] =
    [PermissionType::Read, PermissionType::Create, PermissionType::Update, PermissionType::Delete];

/// `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE)` as an HTTP param validator.
pub(super) struct BucketPermissionsParam(Permissions);

impl BucketPermissionsParam {
    pub(super) fn new() -> Self {
        BucketPermissionsParam(Permissions::new(LIMIT_ARRAY_PARAMS_SIZE as i64, &ALLOWED_PERMISSIONS))
    }
}

impl Validator for BucketPermissionsParam {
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
