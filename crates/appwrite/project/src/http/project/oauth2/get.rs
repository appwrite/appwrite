use super::provider::{MissingCatalog, Provider, available, catalog};
use crate::http::project::*;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context, Reply};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value;
use utopia_validators::object::{Validator, WhiteList};

params! { Params {
    id: param!("providerId", ProviderId, "OAuth2 provider key. For example: github, google, apple."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/oauth2/:provider",
    namespace: "project",
    name: "getProjectOAuth2", sdk: "getOAuth2Provider",
    scopes: &["project.oauth2.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project OAuth2 provider",
    description: "Get a single OAuth2 provider configuration. Credential fields (client secret, p8 file, key/team IDs) are write-only and always returned empty.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Github"), ok!("oAuth2Discord"), ok!("oAuth2Figma"), ok!("oAuth2Dropbox"), ok!("oAuth2Dailymotion"), ok!("oAuth2Bitbucket"), ok!("oAuth2Bitly"), ok!("oAuth2Box"), ok!("oAuth2Autodesk"), ok!("oAuth2Google"), ok!("oAuth2Zoom"), ok!("oAuth2Zoho"), ok!("oAuth2Yandex"), ok!("oAuth2X"), ok!("oAuth2WordPress"), ok!("oAuth2Webflow"), ok!("oAuth2Twitch"), ok!("oAuth2Stripe"), ok!("oAuth2Spotify"), ok!("oAuth2Slack"), ok!("oAuth2Podio"), ok!("oAuth2Notion"), ok!("oAuth2Salesforce"), ok!("oAuth2Yahoo"), ok!("oAuth2HuggingFace"), ok!("oAuth2Instagram"), ok!("oAuth2Patreon"), ok!("oAuth2Strava"), ok!("oAuth2VK"), ok!("oAuth2Netlify"), ok!("oAuth2Clerk"), ok!("oAuth2Supabase"), ok!("oAuth2Railway"), ok!("oAuth2Reddit"), ok!("oAuth2Vercel"), ok!("oAuth2Atlassian"), ok!("oAuth2Line"), ok!("oAuth2Linear"), ok!("oAuth2Roblox"), ok!("oAuth2WorkOS"), ok!("oAuth2Resend"), ok!("oAuth2Bird"), ok!("oAuth2Cloudflare"), ok!("oAuth2Linkedin"), ok!("oAuth2Disqus"), ok!("oAuth2Amazon"), ok!("oAuth2Etsy"), ok!("oAuth2Facebook"), ok!("oAuth2Tradeshift"), ok!("oAuth2Paypal"), ok!("oAuth2Gitlab"), ok!("oAuth2Authentik"), ok!("oAuth2Auth0"), ok!("oAuth2FusionAuth"), ok!("oAuth2Keycloak"), ok!("oAuth2Oidc"), ok!("oAuth2Apple"), ok!("oAuth2Okta"), ok!("oAuth2Kick"), ok!("oAuth2Microsoft"), ok!("oAuth2TikTok"), ok!("oAuth2Kakao"), ok!("oAuth2Naver"), ok!("oAuth2Vipps")],
    serve: Rust(action),
);

struct ProviderId;

impl Parameter for ProviderId {
    fn metadata(&self) -> Value {
        Field::ProviderId.metadata()
    }
}

impl Input for ProviderId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let catalog = catalog().ok_or_else(|| appwrite_core::unported::refuse(context, MissingCatalog))?;
        let ids: Vec<_> =
            catalog.iter().filter(|(_, config)| config["console"] != true).map(|(key, _)| key.as_str()).collect();
        let value =
            context.param("provider").or_else(|| context.param(name)).ok_or_else(|| Error::missing_param(name))?;
        WhiteList::strict(&ids).check(value).map_err(|message| Error::invalid_param(name, &message))?;
        Ok(value.as_str().unwrap_or_default().to_owned())
    }
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let catalog = catalog().ok_or_else(|| ctx.refuse(MissingCatalog))?;
    if !catalog.get(&id).is_some_and(|entry| available(&id, entry)) {
        return Err(Error::new(ErrorType::ProjectProviderUnsupported));
    }

    Ok(ctx.ok(&Provider::new(&id, &ctx.project().oauth_providers, ctx.render())))
}
