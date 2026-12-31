use crate::http::project::inputs::{UpdatedFlag, UpdatedText};
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "oauthClientId",
        UpdatedText(256, 0),
        "'OAuth Client ID' of Notion OAuth2 app. For example: 341d8700-0000-0000-0000-000000446ee3"
    ),
    client_secret: param!(
        "oauthClientSecret",
        UpdatedText(512, 0),
        "'OAuth Client Secret' of Notion OAuth2 app. For example: secret_dLUr4b000000000000000000000000000000lFHAa9"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/notion",
    namespace: "project",
    name: "updateProjectOAuth2Notion", sdk: "updateOAuth2Notion",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Notion",
    description: "Update the project OAuth2 Notion configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Notion")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        enabled,
    } = params;

    update::action(ctx, "notion", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
