use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Box OAuth2 app. For example: deglcs00000000000000000000x2og6y"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Box OAuth2 app. For example: OKM1f100000000000000000000eshEif"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/box",
    namespace: "project",
    name: "updateProjectOAuth2Box", sdk: "updateOAuth2Box",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Box",
    description: "Update the project OAuth2 Box configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Box")],
    serve: Php,
);
