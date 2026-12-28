use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of WordPress OAuth2 app. For example: 130005"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of WordPress OAuth2 app. For example: PlBfJS0000000000000000000000000000000000000000000000000000EdUZJk"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/wordpress",
    namespace: "project",
    name: "updateProjectOAuth2WordPress", sdk: "updateOAuth2WordPress",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 WordPress",
    description: "Update the project OAuth2 WordPress configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2WordPress")],
    serve: Php,
);
