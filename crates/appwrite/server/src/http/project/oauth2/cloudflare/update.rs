use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Cloudflare OAuth2 app. For example: 4b866000000000000000000000c9e4e2"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Cloudflare OAuth2 app. For example: cfoc_5Q6YRl0000000000000000000000000000000000003d214f"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/cloudflare",
    namespace: "project",
    name: "updateProjectOAuth2Cloudflare", sdk: "updateOAuth2Cloudflare",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Cloudflare",
    description: "Update the project OAuth2 Cloudflare configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Cloudflare")],
    serve: Php,
);
