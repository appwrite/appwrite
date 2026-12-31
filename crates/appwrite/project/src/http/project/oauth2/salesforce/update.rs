use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::{ProviderList, ProviderText};
use crate::http::project::oauth2::update::{self, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "customerKey",
        ProviderText(Field::NullableText),
        "'Consumer Key' of Salesforce OAuth2 app. For example: 3MVG9I0000000000000000000000000000000000000000000000000000000000000000000000000C5Aejq"
    ),
    client_secret: param!(
        "customerSecret",
        ProviderText(Field::ClientSecret),
        "'Consumer Secret' of Salesforce OAuth2 app. For example: 3w000000000000e2"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    prompt: param!(
        "prompt",
        ProviderList(Field::SalesforcePrompt),
        "Array of Salesforce OAuth2 prompt values. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. Pass an empty array to use the Salesforce default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/salesforce",
    namespace: "project",
    name: "updateProjectOAuth2Salesforce", sdk: "updateOAuth2Salesforce",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Salesforce",
    description: "Update the project OAuth2 Salesforce configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Salesforce")],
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

    update::action(ctx, "salesforce", Update { client_id, client_secret, enabled, prompt, ..Update::default() }).await
}
