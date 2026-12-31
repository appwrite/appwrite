use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::{MaxAge, ProviderList, ProviderText};
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "clientId",
        ProviderText(Field::NullableText),
        "'Client ID' of Oidc OAuth2 app. For example: qibI2x0000000000000000000000000006L2YFoG"
    ),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Oidc OAuth2 app. For example: Ah68ed000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000003qpcHV"
    ),
    well_known_url: param!(
        "wellKnownURL",
        ProviderText(Field::Url),
        "OpenID Connect well-known configuration URL. When provided, authorization, token, and user info endpoints can be discovered automatically. For example: https://myoauth.com/.well-known/openid-configuration"
    ),
    authorization_url: param!(
        "authorizationURL",
        ProviderText(Field::Url),
        "OpenID Connect authorization endpoint URL. Required when wellKnownURL is not provided. For example: https://myoauth.com/oauth2/authorize"
    ),
    token_url: param!(
        "tokenURL",
        ProviderText(Field::TokenUrl),
        "OpenID Connect token endpoint URL. Required when wellKnownURL is not provided. For example: https://myoauth.com/oauth2/token"
    ),
    user_info_url: param!(
        "userInfoURL",
        ProviderText(Field::UserInfoUrl),
        "OpenID Connect user info endpoint URL. Required when wellKnownURL is not provided. For example: https://myoauth.com/oauth2/userinfo"
    ),
    prompt: param!(
        "prompt",
        ProviderList(Field::OidcPrompt),
        "Array of OpenID Connect prompt values controlling the authentication and consent screens. If \"none\" is included, it must be the only element. \"none\" means: don't display any authentication or consent screens. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. \"select_account\" means: prompt the user to select an account."
    ),
    max_age: param!(
        "maxAge",
        MaxAge,
        "Maximum authentication age in seconds. When set, the user must have authenticated within this many seconds, otherwise they are prompted to re-authenticate."
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/oidc",
    namespace: "project",
    name: "updateProjectOAuth2Oidc", sdk: "updateOAuth2Oidc",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Oidc",
    description: "Update the project OAuth2 Oidc configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Oidc")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        well_known_url,
        authorization_url,
        token_url,
        user_info_url,
        prompt,
        max_age,
        enabled,
    } = params;

    update::action(
        ctx,
        "oidc",
        Update {
            client_id,
            client_secret,
            prompt,
            enabled,
            other: Extras { well_known_url, authorization_url, token_url, user_info_url, max_age, ..Extras::default() },
            ..Update::default()
        },
    )
    .await
}
