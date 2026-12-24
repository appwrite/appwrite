//! `POST /v1/messaging/providers/bird-sms`: `Modules/Messaging/Http/Providers/Bird/Sms/Create.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Choice;
use crate::http::providers::write::{Kind, NewProvider, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    from: param!("from", Text(256, ""), "Sender phone number or alphanumeric sender ID. Format phone numbers with a leading '+' and a country code, e.g., +16175551212."),
    api_key: param!("apiKey", Text(0, ""), "Bird workspace API key."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/bird-sms",
    name: "createBirdSMSProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Bird SMS provider",
    description: "Create a new Bird SMS provider. It sends SMS through Bird with a workspace API key that holds the `sms:write` scope.",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, from, api_key, enabled } = params;

    NewProvider::new(Kind::BIRD_SMS, provider_id, name)
        .credentials([("apiKey", text(api_key))])
        .options([("from", text(from))])
        .create(context, enabled == Some(true))
        .await
}
