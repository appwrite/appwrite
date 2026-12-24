//! `POST /v1/messaging/providers/textmagic`: `Modules/Messaging/Http/Providers/Textmagic/Create.php`.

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
    username: param!("username", Text(0, ""), "Textmagic username."),
    api_key: param!("apiKey", Text(0, ""), "Textmagic apiKey."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/textmagic",
    name: "createTextmagicProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Textmagic provider",
    description: "/docs/references/messaging/create-textmagic-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, from, username, api_key, enabled } = params;

    NewProvider::new(Kind::TEXTMAGIC, provider_id, name)
        .credentials([("username", text(username)), ("apiKey", text(api_key))])
        .options([("from", text(from))])
        .create(context, enabled == Some(true))
        .await
}
