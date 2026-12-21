use crate::http::project::*;

params! { spec Params {
    param!("apiKey", Field::NullableText, "'API Key' of Dailymotion OAuth2 app. For example: 07a9000000000000067f"),
    param!(
        "apiSecret",
        Field::ClientSecret,
        "'API Secret' of Dailymotion OAuth2 app. For example: a399a90000000000000000000000000000d90639"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/dailymotion",
    namespace: "project",
    name: "updateProjectOAuth2Dailymotion", sdk: "updateOAuth2Dailymotion",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Dailymotion",
    description: "Update the project OAuth2 Dailymotion configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Dailymotion")],
    serve: Php,
);
