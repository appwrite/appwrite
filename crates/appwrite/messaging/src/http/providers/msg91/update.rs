//! `PATCH /v1/messaging/providers/msg91/:providerId`: `Modules/Messaging/Http/Providers/Msg91/Update.php`.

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
    template_id: param!("templateId", Text(0, ""), "Msg91 template ID."),
    sender_id: param!("senderId", Text(0, ""), "Msg91 sender ID."),
    auth_key: param!("authKey", Text(0, ""), "Msg91 auth key."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/msg91/:providerId",
    name: "updateMsg91Provider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Msg91 provider",
    description: "/docs/references/messaging/update-msg91-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, template_id, sender_id, auth_key } = params;

    let mut provider = Revision::load(context, Kind::MSG91, &provider_id, name).await?;
    provider.set_credentials([
        ("templateId", text(template_id)),
        ("senderId", text(sender_id)),
        ("authKey", text(auth_key)),
    ]);

    provider.save(context, enabled).await
}
