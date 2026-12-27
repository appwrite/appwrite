use crate::http::project::*;

params! { spec Params {
    param!("appId", Field::NullableText, "'App ID' of Facebook OAuth2 app. For example: 260600000007694"),
    param!(
        "appSecret",
        Field::ClientSecret,
        "'App Secret' of Facebook OAuth2 app. For example: 2d0b2800000000000000000000d38af4"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/facebook",
    namespace: "project",
    name: "updateProjectOAuth2Facebook", sdk: "updateOAuth2Facebook",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Facebook",
    description: "Update the project OAuth2 Facebook configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Facebook")],
    serve: Php,
);
