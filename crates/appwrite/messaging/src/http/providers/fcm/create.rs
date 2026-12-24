//! `POST /v1/messaging/providers/fcm`: `Modules/Messaging/Http/Providers/Fcm/Create.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, ServiceAccount};
use crate::http::providers::write::{Kind, NewProvider};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    service_account: param!("serviceAccountJSON", ServiceAccount, "FCM service account JSON."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/fcm",
    name: "createFcmProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create FCM provider",
    description: "/docs/references/messaging/create-fcm-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    sdk_current: "createFCMProvider",
    sdk_aliases: &[("createFcmProvider", "1.8.0")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, service_account, enabled } = params;

    NewProvider::new(Kind::FCM, provider_id, name)
        .credentials([("serviceAccountJSON", service_account)])
        .create(context, enabled == Some(true))
        .await
}
