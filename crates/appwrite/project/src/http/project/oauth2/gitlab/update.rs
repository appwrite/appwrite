use crate::http::project::*;

params! { spec Params {
    param!(
        "applicationId",
        Field::NullableText,
        "'Application ID' of Gitlab OAuth2 app. For example: d41ffe0000000000000000000000000000000000000000000000000000d5e252"
    ),
    param!(
        "secret",
        Field::ClientSecret,
        "'Secret' of Gitlab OAuth2 app. For example: gloas-838cfa0000000000000000000000000000000000000000000000000000ecbb38"
    ),
    param!("endpoint", Field::Url, "Endpoint URL of self-hosted GitLab instance. For example: https://gitlab.com"),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/gitlab",
    namespace: "project",
    name: "updateProjectOAuth2Gitlab", sdk: "updateOAuth2Gitlab",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Gitlab",
    description: "Update the project OAuth2 Gitlab configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Gitlab")],
    serve: Php,
);
