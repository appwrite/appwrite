use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::{ProviderList, ProviderText};
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!("serviceId", ProviderText(Field::NullableText), "'Service ID' of Apple OAuth2 app. For example: ip.appwrite.app.web"),
    key_id: param!("keyId", ProviderText(Field::NullableText), "'Key ID' of Apple OAuth2 app. For example: P4000000N8"),
    team_id: param!("teamId", ProviderText(Field::NullableText), "'Team ID' of Apple OAuth2 app. For example: D4000000R6"),
    client_secret: param!(
        "p8File",
        ProviderText(Field::PrivateKey),
        "Contents of the Apple OAuth2 app .p8 private key file. The secret key wrapped by the PEM markers is 200 characters long. For example: -----BEGIN PRIVATE KEY-----MIGTAg...jy2Xbna-----END PRIVATE KEY-----"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "Browser-based OAuth2 sign-in status. Set to true to enable new session creation through the redirect flow. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid. Has no effect on native sign-in, which is controlled by nativeEnabled only."
    ),
    native_client_ids: param!(
        "nativeClientIds",
        ProviderList(Field::NativeClients),
        "App bundle IDs accepted as ID token audiences for native Sign in with Apple. For example: com.example.app. Together with the Services ID, these are the only client IDs whose tokens are trusted. Pass an empty array to clear the list."
    ),
    native_enabled: param!(
        "nativeEnabled",
        UpdatedFlag,
        "Native Sign in with Apple status. This is the only switch for creating sessions from ID tokens obtained on device and is independent of enabled. Needs a Services ID or at least one native client ID to match tokens against, but no key or team ID: this method verifies a signature rather than redeeming an authorization code."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/apple",
    namespace: "project",
    name: "updateProjectOAuth2Apple", sdk: "updateOAuth2Apple",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Apple",
    description: "Update the project OAuth2 Apple configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Apple")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        key_id,
        team_id,
        client_secret,
        enabled,
        native_client_ids,
        native_enabled,
    } = params;

    update::action(
        ctx,
        "apple",
        Update {
            client_id,
            client_secret,
            enabled,
            native_client_ids,
            native_enabled,
            other: Extras { key_id, team_id, ..Extras::default() },
            ..Update::default()
        },
    )
    .await
}
