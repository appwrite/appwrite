use crate::http::project::inputs::{LegacyText, PlatformName, WebHostname};
use crate::http::project::platforms::store;
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Document, Value};

/// The stored types that may have a hostname.
const TYPES: &[&str] = &[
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
    "react-native-android",
    "flutter-windows",
    "flutter-linux",
];

params! { Params {
    platform_id: param!("platformId", PlatformUid, "Platform ID."),
    name: param!("name", PlatformName, "Platform name. Max length: 128 chars."),
    hostname: param!("hostname", WebHostname, "Platform web hostname. Max length: 256 chars."),
    key: param!("key", LegacyText, "Package name for Android or bundle ID for iOS or macOS. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/web/:platformId",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms/:platformId"],
    name: "updateProjectWebPlatform", sdk: "updateWebPlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].update"),
    audit: Some(Audit { event: "project.platform.update", resource: "project.platform/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project web platform",
    description: "Update a web platform by its unique ID. Use this endpoint to update the platform's name or hostname.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformWeb")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id, name, hostname, key } = params;
    store::refuse_blank_hostname(&hostname)?;

    let db = ctx.platform_db()?;
    let platform = store::find(ctx, &db, &platform_id).await?;

    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    // Both may be left out, then the stored values stay.
    if !hostname.is_empty() {
        if !TYPES.contains(&platform.string_or_empty("type").as_str()) {
            return Err(Error::new(ErrorType::PlatformMethodUnsupported));
        }
        updates.put("hostname", Value::from(hostname.as_str()));
    }
    if !matches!(key.as_str(), "" | "0") {
        updates.put("key", Value::from(key.as_str()));
    }
    let platform = store::update(ctx, &db, &platform, updates).await?;

    Ok(ctx.ok(&Platform::web(&platform, ctx.render())))
}
