use crate::http::project::inputs::{UpdatedFlag, UpdatedText};
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!("apiKey", UpdatedText(256, 0), "'API Key' of Dailymotion OAuth2 app. For example: 07a9000000000000067f"),
    client_secret: param!(
        "apiSecret",
        UpdatedText(512, 0),
        "'API Secret' of Dailymotion OAuth2 app. For example: a399a90000000000000000000000000000d90639"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/dailymotion",
    namespace: "project",
    name: "updateProjectOAuth2Dailymotion", sdk: "updateOAuth2Dailymotion",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Dailymotion",
    description: "Update the project OAuth2 Dailymotion configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Dailymotion")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { client_id, client_secret, enabled } = params;

    update::action(ctx, "dailymotion", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
