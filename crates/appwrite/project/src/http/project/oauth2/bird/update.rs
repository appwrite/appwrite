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
        "'Client ID' of Bird OAuth2 app. For example: oac_01m7sv000000000000008r9qt6"
    ),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Bird OAuth2 app. For example: D6XGgt0000000000000000000000000000000l7JvQ8"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/bird",
    namespace: "project",
    name: "updateProjectOAuth2Bird", sdk: "updateOAuth2Bird",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Bird",
    description: "Update the project OAuth2 Bird configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Bird")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        enabled,
    } = params;

    update::action(ctx, "bird", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
