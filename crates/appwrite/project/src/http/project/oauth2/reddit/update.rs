use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Reddit OAuth2 app. For example: aBcD0000000000000000aB"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Reddit OAuth2 app. For example: xYz00000000000000000000000000a"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/reddit",
    namespace: "project",
    name: "updateProjectOAuth2Reddit", sdk: "updateOAuth2Reddit",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Reddit",
    description: "Update the project OAuth2 Reddit configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Reddit")],
    serve: Php,
);
