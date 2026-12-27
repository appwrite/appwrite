use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of WorkOS OAuth2 app. For example: client_01H0000000000000000000000"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of WorkOS OAuth2 app. For example: wos0000000000000000000000000000000000000000000000000000000000000"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/workos",
    namespace: "project",
    name: "updateProjectOAuth2WorkOS", sdk: "updateOAuth2WorkOS",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 WorkOS",
    description: "Update the project OAuth2 WorkOS configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2WorkOS")],
    serve: Php,
);
