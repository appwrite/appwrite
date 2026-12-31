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
        "'Client ID' of Hugging Face OAuth2 app. For example: 2ab9cff9-d711-40ad-a91e-b08a49c42d24"
    ),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Hugging Face OAuth2 app. For example: oauth_app_secret_wcLhRtl000000000000000000000xbNdLt"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/huggingface",
    namespace: "project",
    name: "updateProjectOAuth2Hugging Face", sdk: "updateOAuth2HuggingFace",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Hugging Face",
    description: "Update the project OAuth2 Hugging Face configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2HuggingFace")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        enabled,
    } = params;

    update::action(ctx, "huggingface", Update { client_id, client_secret, enabled, ..Update::default() }).await
}
