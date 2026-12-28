use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Auth0 OAuth2 app. For example: OaOkIA000000000000000000005KLSYq"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Auth0 OAuth2 app. For example: zXz0000-00000000000000000000000000000-00000000000000000000PJafnF"
    ),
    param!("endpoint", Field::NullableText, "Domain of Auth0 instance. For example: example.us.auth0.com"),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    param!(
        "prompt",
        Field::Auth0Prompt,
        "Array of Auth0 OAuth2 prompt values. If \"none\" is included, it must be the only element. \"none\" means: don't display any authentication or consent screens. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. Pass an empty array to use the Auth0 default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/auth0",
    namespace: "project",
    name: "updateProjectOAuth2Auth0", sdk: "updateOAuth2Auth0",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Auth0",
    description: "Update the project OAuth2 Auth0 configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Auth0")],
    serve: Php,
);
