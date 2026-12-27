use crate::http::project::*;

params! { spec Params {
    param!("customerKey", Field::NullableText, "'Customer Key' of X OAuth2 app. For example: slzZV0000000000000NFLaWT"),
    param!(
        "secretKey",
        Field::ClientSecret,
        "'Secret Key' of X OAuth2 app. For example: tkEPkp00000000000000000000000000000000000000FTxbI9"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/x",
    namespace: "project",
    name: "updateProjectOAuth2X", sdk: "updateOAuth2X",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 X",
    description: "Update the project OAuth2 X configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2X")],
    serve: Php,
);
