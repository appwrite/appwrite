use crate::http::project::inputs::{UpdatedFlag, UpdatedText};
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "oauth2ClientId",
        UpdatedText(256, 0),
        "'OAuth2 Client ID' of Tradeshift Sandbox OAuth2 app. For example: appwrite-tes00000.0000000000est-app"
    ),
    client_secret: param!(
        "oauth2ClientSecret",
        UpdatedText(512, 0),
        "'OAuth2 Client Secret' of Tradeshift Sandbox OAuth2 app. For example: 7cb52700-0000-0000-0000-000000ca5b83"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/tradeshiftBox",
    namespace: "project",
    name: "updateProjectOAuth2Tradeshift Sandbox", sdk: "updateOAuth2TradeshiftSandbox",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Tradeshift Sandbox",
    description: "Update the project OAuth2 Tradeshift Sandbox configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Tradeshift")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        enabled,
    } = params;

    update::action(ctx, "tradeshiftBox", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
