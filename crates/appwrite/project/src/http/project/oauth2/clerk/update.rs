use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::ProviderText;
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!("clientId", ProviderText(Field::NullableText), "'Client ID' of Clerk OAuth2 app. For example: 0000000000000000"),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Clerk OAuth2 app. For example: 00000000000000000000000000000000"
    ),
    endpoint: param!(
        "endpoint",
        ProviderText(Field::NullableText),
        "Frontend API domain of the Clerk instance. For example: clerk.example.com"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/clerk",
    namespace: "project",
    name: "updateProjectOAuth2Clerk", sdk: "updateOAuth2Clerk",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Clerk",
    description: "Update the project OAuth2 Clerk configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Clerk")],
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
        "clerk",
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
