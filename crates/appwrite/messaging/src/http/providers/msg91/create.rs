//! `POST /v1/messaging/providers/msg91`: `Modules/Messaging/Http/Providers/Msg91/Create.php`.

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
    template_id: param!("templateId", Text(0, ""), "Msg91 template ID"),
    sender_id: param!("senderId", Text(0, ""), "Msg91 sender ID."),
    auth_key: param!("authKey", Text(0, ""), "Msg91 auth key."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/msg91",
    name: "createMsg91Provider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Msg91 provider",
    description: "/docs/references/messaging/create-msg91-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, template_id, sender_id, auth_key, enabled } = params;

    NewProvider::new(Kind::MSG91, provider_id, name)
        .credentials([("templateId", text(template_id)), ("senderId", text(sender_id)), ("authKey", text(auth_key))])
        .options([])
        .create(context, enabled == Some(true))
        .await
}
