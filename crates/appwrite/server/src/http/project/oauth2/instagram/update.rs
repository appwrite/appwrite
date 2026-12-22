use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Instagram OAuth2 app. For example: 00000000000000000000000000000000"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Instagram OAuth2 app. For example: 00000000000000000000000000000000"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/instagram",
    namespace: "project",
    name: "updateProjectOAuth2Instagram", sdk: "updateOAuth2Instagram",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Instagram",
    description: "Update the project OAuth2 Instagram configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Instagram")],
    serve: Php,
);
