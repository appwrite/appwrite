use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Zoom OAuth2 app. For example: QMAC00000000000000w0AQ"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Zoom OAuth2 app. For example: GAWsG4000000000000000000007U01ON"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/zoom",
    namespace: "project",
    name: "updateProjectOAuth2Zoom", sdk: "updateOAuth2Zoom",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Zoom",
    description: "Update the project OAuth2 Zoom configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Zoom")],
    serve: Php,
);
