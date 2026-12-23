use crate::http::project::*;

params! { spec Params {
    param!("appKey", Field::NullableText, "'App Key' of Dropbox OAuth2 app. For example: jl000000000009t"),
    param!("appSecret", Field::ClientSecret, "'App Secret' of Dropbox OAuth2 app. For example: g200000000000vw"),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/dropbox",
    namespace: "project",
    name: "updateProjectOAuth2Dropbox", sdk: "updateOAuth2Dropbox",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Dropbox",
    description: "Update the project OAuth2 Dropbox configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Dropbox")],
    serve: Php,
);
