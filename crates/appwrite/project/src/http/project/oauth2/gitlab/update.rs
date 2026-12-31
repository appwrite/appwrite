use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::ProviderText;
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "applicationId",
        ProviderText(Field::NullableText),
        "'Application ID' of Gitlab OAuth2 app. For example: d41ffe0000000000000000000000000000000000000000000000000000d5e252"
    ),
    client_secret: param!(
        "secret",
        ProviderText(Field::ClientSecret),
        "'Secret' of Gitlab OAuth2 app. For example: gloas-838cfa0000000000000000000000000000000000000000000000000000ecbb38"
    ),
    endpoint: param!("endpoint", ProviderText(Field::Url), "Endpoint URL of self-hosted GitLab instance. For example: https://gitlab.com"),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/gitlab",
    namespace: "project",
    name: "updateProjectOAuth2Gitlab", sdk: "updateOAuth2Gitlab",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Gitlab",
    description: "Update the project OAuth2 Gitlab configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Gitlab")],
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
        "gitlab",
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
