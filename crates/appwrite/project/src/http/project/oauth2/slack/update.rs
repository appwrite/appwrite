use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Slack OAuth2 app. For example: 23000000089.15000000000023"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Slack OAuth2 app. For example: 81656000000000000000000000f3d2fd"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/slack",
    namespace: "project",
    name: "updateProjectOAuth2Slack", sdk: "updateOAuth2Slack",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Slack",
    description: "Update the project OAuth2 Slack configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Slack")],
    serve: Php,
);
