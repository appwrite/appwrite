use crate::http::project::*;

params! { spec Params {
    param!("keyString", Field::NullableText, "'Keystring' of Etsy OAuth2 app. For example: nsgzxh0000000000008j85a2"),
    param!("sharedSecret", Field::ClientSecret, "'Shared Secret' of Etsy OAuth2 app. For example: tp000000ru"),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/etsy",
    namespace: "project",
    name: "updateProjectOAuth2Etsy", sdk: "updateOAuth2Etsy",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Etsy",
    description: "Update the project OAuth2 Etsy configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Etsy")],
    serve: Php,
);
