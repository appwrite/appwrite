use crate::http::project::*;

params! { spec Params {
    param!(
        "oauth2ClientId",
        Field::NullableText,
        "'OAuth2 Client ID' of Tradeshift Sandbox OAuth2 app. For example: appwrite-tes00000.0000000000est-app"
    ),
    param!(
        "oauth2ClientSecret",
        Field::ClientSecret,
        "'OAuth2 Client Secret' of Tradeshift Sandbox OAuth2 app. For example: 7cb52700-0000-0000-0000-000000ca5b83"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/tradeshiftBox",
    namespace: "project",
    name: "updateProjectOAuth2Tradeshift Sandbox", sdk: "updateOAuth2TradeshiftSandbox",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Tradeshift Sandbox",
    description: "Update the project OAuth2 Tradeshift Sandbox configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Tradeshift")],
    serve: Php,
);
