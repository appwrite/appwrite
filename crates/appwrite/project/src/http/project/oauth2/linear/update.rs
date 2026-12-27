use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Linear OAuth2 app. For example: 5e1c0000000000000000000000000000"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Linear OAuth2 app. For example: 9f8e7d6c5b4a00000000000000000000"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/linear",
    namespace: "project",
    name: "updateProjectOAuth2Linear", sdk: "updateOAuth2Linear",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Linear",
    description: "Update the project OAuth2 Linear configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Linear")],
    serve: Php,
);
