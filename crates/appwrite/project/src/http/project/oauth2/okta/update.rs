use crate::http::project::inputs::UpdatedFlag;
use crate::http::project::oauth2::inputs::{ProviderList, ProviderText};
use crate::http::project::oauth2::update::{self, Extras, Update};
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    client_id: param!("clientId", ProviderText(Field::NullableText), "'Client ID' of Okta OAuth2 app. For example: 0oa00000000000000698"),
    client_secret: param!(
        "clientSecret",
        ProviderText(Field::ClientSecret),
        "'Client Secret' of Okta OAuth2 app. For example: Kiq0000000000000000000000000000000000000-00000000000H2L5-3SJ-vRV"
    ),
    domain: param!(
        "domain",
        ProviderText(Field::Domain),
        "Okta company domain. Required when enabling the provider. For example: trial-6400025.okta.com. Example of wrong value: trial-6400025-admin.okta.com, or https://trial-6400025.okta.com/"
    ),
    authorization_server_id: param!(
        "authorizationServerId",
        ProviderText(Field::NullableText),
        "Custom Authorization Servers. Optional, can be left empty or unconfigured. For example: aus000000000000000h7z"
    ),
    enabled: param!(
        "enabled",
        UpdatedFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    prompt: param!(
        "prompt",
        ProviderList(Field::OktaPrompt),
        "Array of Okta OAuth2 prompt values. If \"none\" is included, it must be the only element. \"none\" means: don't display any authentication or consent screens. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. Pass an empty array to use the Okta default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/okta",
    namespace: "project",
    name: "updateProjectOAuth2Okta", sdk: "updateOAuth2Okta",
    scopes: &["project.oauth2.write"],
    event: Some("oauth2.[providerId].update"),
    audit: Some(Audit { event: "project.oauth2.[providerId].update", resource: "project.oauth2/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Okta",
    description: "Update the project OAuth2 Okta configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Okta")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        client_id,
        client_secret,
        domain,
        authorization_server_id,
        enabled,
        prompt,
    } = params;

    update::action(
        ctx,
        "okta",
        Update {
            client_id,
            client_secret,
            enabled,
            prompt,
            other: Extras { domain, authorization_server_id, ..Extras::default() },
            ..Update::default()
        },
    )
    .await
}
