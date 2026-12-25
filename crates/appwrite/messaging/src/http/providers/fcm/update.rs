//! `PATCH /v1/messaging/providers/fcm/:providerId`: `Modules/Messaging/Http/Providers/Fcm/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Validator;
use utopia_validators::object::json::Fcm;

use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, ServiceAccount};
use crate::http::providers::write::{Kind, Revision};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    service_account: param!("serviceAccountJSON", ServiceAccount, "FCM service account JSON."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/fcm/:providerId",
    name: "updateFcmProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update FCM provider",
    description: "/docs/references/messaging/update-fcm-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    sdk_current: "updateFCMProvider",
    sdk_aliases: &[("updateFcmProvider", "1.8.0")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, service_account } = params;

    let mut provider = Revision::load(context, Kind::FCM, &provider_id, name).await?;
    let sent = service_account.is_some();
    provider.replace_credentials("serviceAccountJSON", service_account);
    // One stored before it was checked is not enabled as it is.
    if !sent
        && enabled == Some(true)
        && let Some(stored) = provider.credential("serviceAccountJSON")
    {
        Fcm.check(&stored.to_json())
            .map_err(|reason| Error::with_message(ErrorType::GeneralArgumentInvalid, reason))?;
    }

    provider.save(context, enabled).await
}
