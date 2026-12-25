//! `PATCH /v1/messaging/providers/telesign/:providerId`: `Modules/Messaging/Http/Providers/Telesign/Update.php`.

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
    customer_id: param!("customerId", Text(0, ""), "Telesign customer ID."),
    api_key: param!("apiKey", Text(0, ""), "Telesign API key."),
    from: param!("from", Text(256, ""), "Sender number."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/telesign/:providerId",
    name: "updateTelesignProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Telesign provider",
    description: "/docs/references/messaging/update-telesign-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, customer_id, api_key, from } = params;

    let mut provider = Revision::load(context, Kind::TELESIGN, &provider_id, name).await?;
    provider.set_options([("from", text(from))]);
    provider.set_credentials([("customerId", text(customer_id)), ("apiKey", text(api_key))]);

    provider.save(context, enabled).await
}
