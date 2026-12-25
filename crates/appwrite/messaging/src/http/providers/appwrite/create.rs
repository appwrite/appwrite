//! `POST /v1/messaging/providers/appwrite`: `Modules/Messaging/Http/Providers/Appwrite/Create.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::fields::{MAX_QOS, PUSH_LEDGER_RETENTION, Setting, integer};
use crate::http::providers::fields::Choice;
use crate::http::providers::write::{Kind, NewProvider};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    qos: param!("qos", Setting(MAX_QOS), "Default QoS for topics on this provider (0 or 1). Null lets the subscriber choose."),
    expiry: param!("expiry", Setting(PUSH_LEDGER_RETENTION), "Default message retention in seconds for offline delivery. Max 7 days (604800). Applies to topics with a null expiry; the lowest across enabled Appwrite providers wins."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/appwrite",
    name: "createAppwriteProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Appwrite provider",
    description: "/docs/references/messaging/create-appwrite-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, qos, expiry } = params;

    NewProvider::new(Kind::APPWRITE, provider_id, name)
        .options([("qos", Some(integer(qos.flatten()))), ("expiry", Some(integer(expiry.flatten())))])
        .create(context, enabled.unwrap_or(true))
        .await
}
