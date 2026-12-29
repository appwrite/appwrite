use crate::http::project::inputs::{LegacyText, PlatformName, WebHostname};
use crate::http::project::platforms::store::{self, NewPlatform};
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::database::project::map_platform_type;
use appwrite_core::platform::params::PlatformCustomId;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value;
use utopia_validators::object::{Validator, WhiteList};

/// The types the old address of this route takes.
const LEGACY_TYPES: &[&str] = &[
    "web",
    "flutter-web",
    "unity",
    "flutter-macos",
    "flutter-ios",
    "react-native-ios",
    "apple-ios",
    "apple-macos",
    "apple-watchos",
    "apple-tvos",
    "flutter-android",
    "android",
    "react-native-android",
    "flutter-linux",
    "flutter-windows",
];

params! { Params {
    platform_id: param!("platformId", PlatformCustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", PlatformName, "Platform name. Max length: 128 chars."),
    hostname: param!("hostname", WebHostname, "Platform web hostname. Max length: 256 chars."),
    key: param!("key", LegacyText, "Deprecated: Package name for Android or bundle ID for iOS or macOS. Max length: 256 chars."),
    r#type: param!("type", LegacyText, "Deprecated: Platform type. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/platforms/web",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms"],
    name: "createProjectWebPlatform", sdk: "createWebPlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].create"),
    audit: Some(Audit { event: "project.platform.create", resource: "project.platform/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create project web platform",
    description: "Create a new web platform for your project. Use this endpoint to register a new platform where your users will run your application which will interact with the Appwrite API.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "platformWeb")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id, name, hostname, key, r#type } = params;

    let r#type = current_type(r#type)?;
    store::refuse_blank_hostname(&hostname)?;
    if is_empty(&key) && r#type.is_empty() && hostname.is_empty() {
        return Err(Error::missing_param("hostname"));
    }
    let platform = NewPlatform {
        id: platform_id,
        r#type: if r#type.is_empty() { "web" } else { &r#type },
        name: &name,
        key: &key,
        hostname: &hostname,
        fingerprints: None,
        integrity: None,
    };
    let platform = store::create(ctx, platform).await?;

    Ok(ctx.created(&Platform::web(&platform, ctx.render())))
}

/// The check ignores the case, the mapping does not: a type in another case becomes a web platform.
fn current_type(legacy: String) -> Result<String> {
    if is_empty(&legacy) {
        return Ok(String::new());
    }
    let validator = WhiteList::new(LEGACY_TYPES);
    if !validator.is_valid(&Value::from(legacy.as_str())) {
        let message = format!("Param \"type\" is invalid: {}", validator.description());
        return Err(Error::with_message(ErrorType::GeneralBadRequest, message));
    }

    Ok(if LEGACY_TYPES.contains(&legacy.as_str()) { map_platform_type(&legacy) } else { String::new() })
}

/// PHP's `empty()` of a string.
fn is_empty(text: &str) -> bool {
    matches!(text, "" | "0")
}
