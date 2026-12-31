//! `PATCH /v1/messaging/providers/vonage-messages/:providerId`: `Modules/Messaging/Http/Providers/VonageMessages/Update.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Choice;
use crate::http::providers::write::{Kind, Revision, text};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    api_key: param!("apiKey", Text(0, ""), "Vonage API key."),
    api_secret: param!("apiSecret", Text(0, ""), "Vonage API secret."),
    from: param!("from", Text(256, ""), "Sender number."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/vonage-messages/:providerId",
    name: "updateVonageMessagesProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Vonage Messages provider",
    description: "/docs/references/messaging/update-vonage-messages-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, api_key, api_secret, from } = params;

    let mut provider = Revision::load(context, Kind::VONAGE_MESSAGES, &provider_id, name).await?;
    provider.set_options([("from", text(from))]);
    provider.set_credentials([("apiKey", text(api_key)), ("apiSecret", text(api_secret))]);

    provider.save(context, enabled).await
}
