use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Oidc OAuth2 app. For example: qibI2x0000000000000000000000000006L2YFoG"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Oidc OAuth2 app. For example: Ah68ed000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000003qpcHV"
    ),
    param!(
        "wellKnownURL",
        Field::Url,
        "OpenID Connect well-known configuration URL. When provided, authorization, token, and user info endpoints can be discovered automatically. For example: https://myoauth.com/.well-known/openid-configuration"
    ),
    param!(
        "authorizationURL",
        Field::Url,
        "OpenID Connect authorization endpoint URL. Required when wellKnownURL is not provided. For example: https://myoauth.com/oauth2/authorize"
    ),
    param!(
        "tokenURL",
        Field::TokenUrl,
        "OpenID Connect token endpoint URL. Required when wellKnownURL is not provided. For example: https://myoauth.com/oauth2/token"
    ),
    param!(
        "userInfoURL",
        Field::UserInfoUrl,
        "OpenID Connect user info endpoint URL. Required when wellKnownURL is not provided. For example: https://myoauth.com/oauth2/userinfo"
    ),
    param!(
        "prompt",
        Field::OidcPrompt,
        "Array of OpenID Connect prompt values controlling the authentication and consent screens. If \"none\" is included, it must be the only element. \"none\" means: don't display any authentication or consent screens. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. \"select_account\" means: prompt the user to select an account."
    ),
    param!(
        "maxAge",
        Field::MaxAge,
        "Maximum authentication age in seconds. When set, the user must have authenticated within this many seconds, otherwise they are prompted to re-authenticate."
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/oidc",
    namespace: "project",
    name: "updateProjectOAuth2Oidc", sdk: "updateOAuth2Oidc",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Oidc",
    description: "Update the project OAuth2 Oidc configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Oidc")],
    serve: Php,
);
