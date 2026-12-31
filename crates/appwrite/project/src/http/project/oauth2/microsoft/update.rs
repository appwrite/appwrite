use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::{ProviderList, ProviderText};
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!(
        "applicationId",
        ProviderText(Field::NullableText),
        "'Entra ID Application ID, also known as Client ID' of Microsoft OAuth2 app. For example: 00001111-aaaa-2222-bbbb-3333cccc4444"
    ),
    client_secret: param!(
        "applicationSecret",
        ProviderText(Field::ClientSecret),
        "'Entra ID Application Secret, also known as Client Secret' of Microsoft OAuth2 app. For example: A1bC2dE3fH4iJ5kL6mN7oP8qR9sT0u"
    ),
    tenant: param!(
        "tenant",
        ProviderText(Field::NullableText),
        "Microsoft Entra ID tenant identifier. Use 'common', 'organizations', 'consumers' or a specific tenant ID. For example: common"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    prompt: param!(
        "prompt",
        ProviderList(Field::MicrosoftPrompt),
        "Array of Microsoft OAuth2 prompt values. \"none\" means: don't display any authentication or consent screens. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. \"select_account\" means: prompt the user to select an account. Pass an empty array to use the Microsoft default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/microsoft",
    namespace: "project",
    name: "updateProjectOAuth2Microsoft", sdk: "updateOAuth2Microsoft",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Microsoft",
    description: "Update the project OAuth2 Microsoft configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Microsoft")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        tenant,
        enabled,
        prompt,
    } = params;

    update::action(
        ctx,
        "microsoft",
        Update {
            client_id,
            client_secret,
            enabled,
            prompt,
            other: Extras { tenant, ..Extras::default() },
            ..Update::default()
        },
    )
    .await
}
