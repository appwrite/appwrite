use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::ProviderText;
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!("clientId", ProviderText(Field::NullableText), "'Client ID' of Keycloak OAuth2 app. For example: appwrite-o0000000st-app"),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Keycloak OAuth2 app. For example: jdjrJd00000000000000000000HUsaZO"
    ),
    endpoint: param!("endpoint", ProviderText(Field::NullableText), "Domain of Keycloak instance. For example: keycloak.example.com"),
    realm_name: param!("realmName", ProviderText(Field::NullableText), "Keycloak realm name. For example: appwrite-realm"),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/keycloak",
    namespace: "project",
    name: "updateProjectOAuth2Keycloak", sdk: "updateOAuth2Keycloak",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Keycloak",
    description: "Update the project OAuth2 Keycloak configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Keycloak")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        endpoint,
        realm_name,
        enabled,
    } = params;

    update::action(
        ctx,
        "keycloak",
        Update {
            client_id,
            client_secret,
            enabled,
            other: Extras { endpoint, realm_name, ..Extras::default() },
            ..Update::default()
        },
    )
    .await
}
