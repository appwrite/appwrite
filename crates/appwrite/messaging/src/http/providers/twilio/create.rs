//! `POST /v1/messaging/providers/twilio`: `Modules/Messaging/Http/Providers/Twilio/Create.php`.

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
    account_sid: param!("accountSid", Text(0, ""), "Twilio account secret ID."),
    auth_token: param!("authToken", Text(0, ""), "Twilio authentication token."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/twilio",
    name: "createTwilioProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Twilio provider",
    description: "/docs/references/messaging/create-twilio-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, from, account_sid, auth_token, enabled } = params;

    NewProvider::new(Kind::TWILIO, provider_id, name)
        .credentials([("accountSid", text(account_sid)), ("authToken", text(auth_token))])
        .options([("from", text(from))])
        .create(context, enabled == Some(true))
        .await
}
