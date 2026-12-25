//! `PATCH /v1/messaging/providers/telnyx/:providerId`: `Modules/Messaging/Http/Providers/Telnyx/Update.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, Phone};
use crate::http::providers::write::{Kind, Revision, text};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    api_key: param!("apiKey", Text(0, ""), "Telnyx API key."),
    from: param!("from", Phone(true), "Sender Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/telnyx/:providerId",
    name: "updateTelnyxProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Telnyx provider",
    description: "Update the Telnyx provider.",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, api_key, from } = params;

    let mut provider = Revision::load(context, Kind::TELNYX, &provider_id, name).await?;
    provider.set_options([("from", text(from))]);
    provider.set_credentials([("apiKey", text(api_key))]);

    provider.save(context, enabled).await
}
