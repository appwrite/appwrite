//! `POST /v1/messaging/providers/mailtrap`: `Modules/Messaging/Http/Providers/Mailtrap/Create.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, DisplayName, Switch};
use crate::http::providers::write::{Kind, NewProvider, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    api_key: param!("apiKey", Text(0, ""), "Mailtrap API token."),
    is_eu_region: param!("isEuRegion", Switch(false), "Set to true if the Mailtrap account is in the EU region."),
    from_name: param!("fromName", DisplayName, "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address. Its domain must be verified in Mailtrap."),
    reply_to_name: param!("replyToName", DisplayName, "Name set in the reply to field for the mail. Default value is sender name."),
    reply_to_email: param!("replyToEmail", OptionalEmail, "Email set in the reply to field for the mail. Default value is sender email."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/mailtrap",
    name: "createMailtrapProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Mailtrap provider",
    description: "Create a new Mailtrap provider. It sends email through Mailtrap's Email API with an API token that can send from the sender's domain.",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        provider_id,
        name,
        api_key,
        is_eu_region,
        from_name,
        from_email,
        reply_to_name,
        reply_to_email,
        enabled,
    } = params;

    let sender = Sender { from_name, from_email, reply_to_name, reply_to_email };
    NewProvider::new(Kind::MAILTRAP, provider_id, name)
        .credentials([("isEuRegion", Some(Value::Bool(is_eu_region))), ("apiKey", text(api_key))])
        .options(sender.all())
        .create(context, enabled == Some(true))
        .await
}
