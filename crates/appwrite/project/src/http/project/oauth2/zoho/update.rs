use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::{ProviderList, ProviderText};
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "clientId",
        ProviderText(Field::NullableText),
        "'Client ID' of Zoho OAuth2 app. For example: 1000.83C178000000000000000000RPNX0B"
    ),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Zoho OAuth2 app. For example: fb5cac000000000000000000000000000000a68f6e"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    prompt: param!(
        "prompt",
        ProviderList(Field::ZohoPrompt),
        "Array of Zoho OAuth2 prompt values. \"consent\" means: prompt the user for consent. Pass an empty array to use the Zoho default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/zoho",
    namespace: "project",
    name: "updateProjectOAuth2Zoho", sdk: "updateOAuth2Zoho",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Zoho",
    description: "Update the project OAuth2 Zoho configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Zoho")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        enabled,
        prompt,
    } = params;

    update::action(ctx, "zoho", Update { client_id, client_secret, enabled, prompt, ..Update::default() }).await
}
