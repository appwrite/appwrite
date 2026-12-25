//! `POST /v1/messaging/providers/ses`: `Modules/Messaging/Http/Providers/Ses/Create.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, DisplayName};
use crate::http::providers::write::{Kind, NewProvider, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    access_key: param!("accessKey", Text(0, ""), "AWS access key ID."),
    secret_key: param!("secretKey", Text(0, ""), "AWS secret access key."),
    region: param!("region", Text(128, ""), "AWS region, for example us-east-1."),
    from_name: param!("fromName", DisplayName, "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address."),
    reply_to_name: param!("replyToName", DisplayName, "Name set in the reply to field for the mail. Default value is sender name."),
    reply_to_email: param!("replyToEmail", OptionalEmail, "Email set in the reply to field for the mail. Default value is sender email."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/ses",
    name: "createSesProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Amazon SES provider",
    description: "/docs/references/messaging/create-ses-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        provider_id,
        name,
        access_key,
        secret_key,
        region,
        from_name,
        from_email,
        reply_to_name,
        reply_to_email,
        enabled,
    } = params;

    let sender = Sender { from_name, from_email, reply_to_name, reply_to_email };
    NewProvider::new(Kind::SES, provider_id, name)
        .credentials([("accessKey", text(access_key)), ("secretKey", text(secret_key)), ("region", text(region))])
        .options(sender.all())
        .create(context, enabled == Some(true))
        .await
}
