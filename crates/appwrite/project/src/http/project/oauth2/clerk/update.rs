use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Clerk OAuth2 app. For example: 0000000000000000"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Clerk OAuth2 app. For example: 00000000000000000000000000000000"
    ),
    param!(
        "endpoint",
        Field::NullableText,
        "Frontend API domain of the Clerk instance. For example: clerk.example.com"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/clerk",
    namespace: "project",
    name: "updateProjectOAuth2Clerk", sdk: "updateOAuth2Clerk",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Clerk",
    description: "Update the project OAuth2 Clerk configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Clerk")],
    serve: Php,
);
