use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client key' of TikTok OAuth2 app. For example: awz000000000tyw0"),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client secret' of TikTok OAuth2 app. For example: 6wXewM00000000000000000000yXnite"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/tiktok",
    namespace: "project",
    name: "updateProjectOAuth2TikTok", sdk: "updateOAuth2TikTok",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 TikTok",
    description: "Update the project OAuth2 TikTok configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2TikTok")],
    serve: Php,
);
