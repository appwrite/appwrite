use crate::http::project::inputs::{UpdatedFlag, UpdatedText};
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "clientId",
        UpdatedText(256, 0),
        "'Client ID' of Bitly OAuth2 app. For example: d95151000000000000000000000000000067af9b"
    ),
    client_secret: param!(
        "clientSecret",
        UpdatedText(512, 0),
        "'Client Secret' of Bitly OAuth2 app. For example: a13e250000000000000000000000000000d73095"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/bitly",
    namespace: "project",
    name: "updateProjectOAuth2Bitly", sdk: "updateOAuth2Bitly",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Bitly",
    description: "Update the project OAuth2 Bitly configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Bitly")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { client_id, client_secret, enabled } = params;

    update::action(ctx, "bitly", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
