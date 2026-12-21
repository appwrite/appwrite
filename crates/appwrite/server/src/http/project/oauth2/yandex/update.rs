use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Yandex OAuth2 app. For example: 6a8a6a0000000000000000000091483c"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Yandex OAuth2 app. For example: bbf98500000000000000000000c75a63"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/yandex",
    namespace: "project",
    name: "updateProjectOAuth2Yandex", sdk: "updateOAuth2Yandex",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Yandex",
    description: "Update the project OAuth2 Yandex configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Yandex")],
    serve: Php,
);
