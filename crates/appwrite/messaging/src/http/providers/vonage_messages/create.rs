//! `POST /v1/messaging/providers/vonage-messages`: `Modules/Messaging/Http/Providers/VonageMessages/Create.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, Phone};
use crate::http::providers::write::{Kind, NewProvider, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    from: param!("from", Phone(false), "Sender Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    api_key: param!("apiKey", Text(0, ""), "Vonage API key."),
    api_secret: param!("apiSecret", Text(0, ""), "Vonage API secret."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/vonage-messages",
    name: "createVonageMessagesProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Vonage Messages provider",
    description: "/docs/references/messaging/create-vonage-messages-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, from, api_key, api_secret, enabled } = params;

    NewProvider::new(Kind::VONAGE_MESSAGES, provider_id, name)
        .credentials([("apiKey", text(api_key)), ("apiSecret", text(api_secret))])
        .options([("from", text(from))])
        .create(context, enabled == Some(true))
        .await
}
