use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::ProviderText;
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "clientId",
        ProviderText(Field::NullableText),
        "'Client ID' of FusionAuth OAuth2 app. For example: b2222c00-0000-0000-0000-000000862097"
    ),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of FusionAuth OAuth2 app. For example: Jx4s0C0000000000000000000000000000000wGqLsc"
    ),
    endpoint: param!("endpoint", ProviderText(Field::NullableText), "Domain of FusionAuth instance. For example: example.fusionauth.io"),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/fusionauth",
    namespace: "project",
    name: "updateProjectOAuth2FusionAuth", sdk: "updateOAuth2FusionAuth",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 FusionAuth",
    description: "Update the project OAuth2 FusionAuth configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2FusionAuth")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        endpoint,
        enabled,
    } = params;

    update::action(
        ctx,
        "fusionauth",
        Update {
            client_id,
            client_secret,
            enabled,
            other: Extras { endpoint, ..Extras::default() },
            ..Update::default()
        },
    )
    .await
}
