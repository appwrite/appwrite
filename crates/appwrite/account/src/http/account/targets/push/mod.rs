//! The push targets of the account: the device tokens its sessions register.

pub mod create;
pub mod delete;
pub mod update;

use php_std::value as php;
use serde_json::Value as Json;
use utopia_database::{Database, Document, PermissionType, Query};

use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;

/// `MESSAGE_TYPE_PUSH`.
pub(super) const PUSH: &str = "push";
/// `APP_LIMIT_SUBQUERY`.
pub(super) const LIMIT_SUBQUERY: i64 = 1000;

/// The name a push target takes from the device that registers it:
/// `"{$device['deviceBrand']} {$device['deviceModel']}"`.
pub(super) fn device_name(context: &ActionContext<'_>) -> String {
    let device = appwrite_core::detector::detect(&context.user_agent(""));
    format!("{} {}", device.device_brand.unwrap_or_default(), device.device_model.unwrap_or_default())
}

/// The oldest enabled APNs provider registered for the app `bundle_id` and,
/// when one is named, the APNs `environment` (`sandbox` or `production`).
/// A provider's legacy `bundle` credential names its app before `bundleId`.
pub(super) async fn apns_provider(db: &Database, bundle_id: &str, environment: &str) -> Result<Option<Document>> {
    let queries = vec![
        Query::equal("provider", ["apns"]),
        Query::equal("type", [PUSH]),
        Query::equal("enabled", [true]),
        Query::order_asc("$sequence", None),
        Query::limit(LIMIT_SUBQUERY),
    ];
    let candidates = db.authorization().skip(db.find("providers", queries, PermissionType::Read)).await?;
    Ok(candidates.into_iter().find(|candidate| {
        let sandbox =
            candidate.json("options").and_then(|options| options.get("sandbox").map(php::truthy)).unwrap_or(false);
        let credentials = candidate.json("credentials").unwrap_or(Json::Null);
        let set = |key: &str| credentials.get(key).filter(|value| !value.is_null());
        let bundle = set("bundle").or_else(|| set("bundleId"));
        let named = bundle.is_some_and(|bundle| bundle.as_str() == Some(bundle_id));
        named && (environment.is_empty() || sandbox == (environment == "sandbox"))
    }))
}
