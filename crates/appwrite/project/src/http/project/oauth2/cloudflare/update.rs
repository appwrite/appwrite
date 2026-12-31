use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::ProviderText;
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "clientId",
        ProviderText(Field::NullableText),
        "'Client ID' of Cloudflare OAuth2 app. For example: 4b866000000000000000000000c9e4e2"
    ),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Cloudflare OAuth2 app. For example: cfoc_5Q6YRl0000000000000000000000000000000000003d214f"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/cloudflare",
    namespace: "project",
    name: "updateProjectOAuth2Cloudflare", sdk: "updateOAuth2Cloudflare",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Cloudflare",
    description: "Update the project OAuth2 Cloudflare configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Cloudflare")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        enabled,
    } = params;

    update::action(ctx, "cloudflare", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
