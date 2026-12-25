//! `PATCH /v1/messaging/providers/ses/:providerId`: `Modules/Messaging/Http/Providers/Ses/Update.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Choice;
use crate::http::providers::write::{Kind, Revision, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    access_key: param!("accessKey", Text(0, ""), "AWS access key ID."),
    secret_key: param!("secretKey", Text(0, ""), "AWS secret access key."),
    region: param!("region", Text(128, ""), "AWS region, for example us-east-1."),
    from_name: param!("fromName", Text(128, ""), "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address."),
    reply_to_name: param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    reply_to_email: param!("replyToEmail", Text(128, ""), "Email set in the Reply To field for the mail. Default value is Sender Email."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/ses/:providerId",
    name: "updateSesProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Amazon SES provider",
    description: "/docs/references/messaging/update-ses-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        provider_id,
        name,
        enabled,
        access_key,
        secret_key,
        region,
        from_name,
        from_email,
        reply_to_name,
        reply_to_email,
    } = params;

    let mut provider = Revision::load(context, Kind::SES, &provider_id, name).await?;
    provider.set_options(Sender { from_name, from_email, reply_to_name, reply_to_email }.sent());
    provider.set_credentials([
        ("accessKey", text(access_key)),
        ("secretKey", text(secret_key)),
        ("region", text(region)),
    ]);

    provider.save(context, enabled).await
}
