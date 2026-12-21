use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Bitly OAuth2 app. For example: d95151000000000000000000000000000067af9b"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Bitly OAuth2 app. For example: a13e250000000000000000000000000000d73095"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/bitly",
    namespace: "project",
    name: "updateProjectOAuth2Bitly", sdk: "updateOAuth2Bitly",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Bitly",
    description: "Update the project OAuth2 Bitly configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Bitly")],
    serve: Php,
);
