//! `PATCH /v1/messaging/providers/apns/:providerId`: `Modules/Messaging/Http/Providers/Apns/Update.php`.

use utopia_database::Value;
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
    auth_key: param!("authKey", Text(0, ""), "APNS authentication key."),
    auth_key_id: param!("authKeyId", Text(0, ""), "APNS authentication key ID."),
    team_id: param!("teamId", Text(0, ""), "APNS team ID."),
    bundle_id: param!("bundleId", Text(0, ""), "APNS bundle ID."),
    sandbox: param!("sandbox", Choice, "Use APNS sandbox environment."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/apns/:providerId",
    name: "updateApnsProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update APNS provider",
    description: "/docs/references/messaging/update-apns-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    sdk_current: "updateAPNSProvider",
    sdk_aliases: &[("updateApnsProvider", "1.8.0")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, auth_key, auth_key_id, team_id, bundle_id, sandbox } = params;

    let mut provider = Revision::load(context, Kind::APNS, &provider_id, name).await?;
    // Earlier updates stored the bundle ID under `bundle`.
    provider.rename_credential("bundle", "bundleId");
    provider.set_credentials([
        ("authKey", text(auth_key)),
        ("authKeyId", text(auth_key_id)),
        ("teamId", text(team_id)),
        ("bundleId", text(bundle_id)),
    ]);
    provider.set_options([("sandbox", sandbox.map(Value::Bool))]);

    provider.save(context, enabled).await
}
