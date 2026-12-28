use crate::http::project::*;

params! { spec Params {
    param!("key", Field::NullableText, "'Key' of Bitbucket OAuth2 app. For example: Knt70000000000ByRc"),
    param!(
        "secret",
        Field::ClientSecret,
        "'Secret' of Bitbucket OAuth2 app. For example: NMfLZJ00000000000000000000TLQdDx"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/bitbucket",
    namespace: "project",
    name: "updateProjectOAuth2Bitbucket", sdk: "updateOAuth2Bitbucket",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Bitbucket",
    description: "Update the project OAuth2 Bitbucket configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Bitbucket")],
    serve: Php,
);
