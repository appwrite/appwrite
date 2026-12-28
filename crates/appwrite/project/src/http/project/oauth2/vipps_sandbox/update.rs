use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Vipps MobilePay Sandbox OAuth2 app. For example: 9a3a4b3e-0000-0000-0000-0f1a6d1c3b2e"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Vipps MobilePay Sandbox OAuth2 app. For example: Ay1jb000000000000000000000000000000Vx3k"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/vippsSandbox",
    namespace: "project",
    name: "updateProjectOAuth2Vipps MobilePay Sandbox", sdk: "updateOAuth2VippsSandbox",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Vipps MobilePay Sandbox",
    description: "Update the project OAuth2 Vipps MobilePay Sandbox configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Vipps")],
    serve: Php,
);
