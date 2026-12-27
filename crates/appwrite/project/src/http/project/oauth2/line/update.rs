use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of LINE OAuth2 app. For example: 1650000000"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of LINE OAuth2 app. For example: a1b2c3d4e5f600000000000000000000"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/line",
    namespace: "project",
    name: "updateProjectOAuth2LINE", sdk: "updateOAuth2Line",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 LINE",
    description: "Update the project OAuth2 LINE configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Line")],
    serve: Php,
);
