use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Roblox OAuth2 app. For example: 1234567890123456789"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Roblox OAuth2 app. For example: RBX-0000000000000000000000000000000000000000000000000000000000000000000000"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/roblox",
    namespace: "project",
    name: "updateProjectOAuth2Roblox", sdk: "updateOAuth2Roblox",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Roblox",
    description: "Update the project OAuth2 Roblox configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Roblox")],
    serve: Php,
);
