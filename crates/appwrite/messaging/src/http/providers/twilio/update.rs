//! `PATCH /v1/messaging/providers/twilio/:providerId`: `Modules/Messaging/Http/Providers/Twilio/Update.php`.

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
    account_sid: param!("accountSid", Text(0, ""), "Twilio account secret ID."),
    auth_token: param!("authToken", Text(0, ""), "Twilio authentication token."),
    from: param!("from", Text(256, ""), "Sender phone number or alphanumeric sender ID. Format phone numbers with a leading '+' and a country code, e.g., +16175551212."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/twilio/:providerId",
    name: "updateTwilioProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Twilio provider",
    description: "/docs/references/messaging/update-twilio-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, account_sid, auth_token, from } = params;

    let mut provider = Revision::load(context, Kind::TWILIO, &provider_id, name).await?;
    provider.set_options([("from", text(from))]);
    provider.set_credentials([("accountSid", text(account_sid)), ("authToken", text(auth_token))]);

    provider.save(context, enabled).await
}
