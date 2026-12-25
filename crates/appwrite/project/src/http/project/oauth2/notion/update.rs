use crate::http::project::*;

params! { spec Params {
    param!(
        "oauthClientId",
        Field::NullableText,
        "'OAuth Client ID' of Notion OAuth2 app. For example: 341d8700-0000-0000-0000-000000446ee3"
    ),
    param!(
        "oauthClientSecret",
        Field::ClientSecret,
        "'OAuth Client Secret' of Notion OAuth2 app. For example: secret_dLUr4b000000000000000000000000000000lFHAa9"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/notion",
    namespace: "project",
    name: "updateProjectOAuth2Notion", sdk: "updateOAuth2Notion",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Notion",
    description: "Update the project OAuth2 Notion configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Notion")],
    serve: Php,
);
