//! `PATCH /v1/messaging/providers/appwrite/:providerId`: `Modules/Messaging/Http/Providers/Appwrite/Update.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::fields::{MAX_QOS, PUSH_LEDGER_RETENTION, Setting, integer};
use crate::http::providers::fields::Choice;
use crate::http::providers::write::{Kind, Revision};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    qos: param!("qos", Setting(MAX_QOS), "Default QoS for topics on this provider (0 or 1). Null lets the subscriber choose."),
    expiry: param!("expiry", Setting(PUSH_LEDGER_RETENTION), "Default message retention in seconds for offline delivery. Max 7 days (604800). Applies to topics with a null expiry; the lowest across enabled Appwrite providers wins."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/appwrite/:providerId",
    name: "updateAppwriteProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Appwrite provider",
    description: "/docs/references/messaging/update-appwrite-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, qos, expiry } = params;

    let mut provider = Revision::load(context, Kind::APPWRITE, &provider_id, name).await?;
    // An explicit null resets these two.
    provider.set_options([("qos", qos.map(integer)), ("expiry", expiry.map(integer))]);

    provider.save(context, enabled).await
}
