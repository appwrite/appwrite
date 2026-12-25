//! `POST /v1/messaging/providers/apns`: `Modules/Messaging/Http/Providers/Apns/Create.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::{ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, Switch};
use crate::http::providers::write::{Kind, NewProvider, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    auth_key: param!("authKey", Text(0, ""), "APNS authentication key."),
    auth_key_id: param!("authKeyId", Text(0, ""), "APNS authentication key ID."),
    team_id: param!("teamId", Text(0, ""), "APNS team ID."),
    bundle_id: param!("bundleId", Text(0, ""), "APNS bundle ID."),
    sandbox: param!("sandbox", Switch(false), "Use APNS sandbox environment."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/apns",
    name: "createApnsProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create APNS provider",
    description: "/docs/references/messaging/create-apns-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    sdk_current: "createAPNSProvider",
    sdk_aliases: &[("createApnsProvider", "1.8.0")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, auth_key, auth_key_id, team_id, bundle_id, sandbox, enabled } = params;

    NewProvider::new(Kind::APNS, provider_id, name)
        .credentials([
            ("authKey", text(auth_key)),
            ("authKeyId", text(auth_key_id)),
            ("teamId", text(team_id)),
            ("bundleId", text(bundle_id)),
        ])
        .options([("sandbox", Some(Value::Bool(sandbox)))])
        .create(context, enabled == Some(true))
        .await
}
