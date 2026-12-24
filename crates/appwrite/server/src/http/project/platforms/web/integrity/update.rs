use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::PlatformId, "Platform ID."),
    param!("provider", Field::WebIntegrityProvider, "Integrity provider. Can be one of: proof-of-work, turnstile, recaptcha, or null to remove it."),
    param!("secret", Field::CaptchaSecret, "Secret key of the captcha site, from the Cloudflare or Google dashboard. Required with turnstile and recaptcha. Max length: 512 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/platforms/web/:platformId/integrity",
    namespace: "project",
    name: "updateProjectWebPlatformIntegrity", sdk: "updateWebPlatformIntegrity",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project web platform integrity",
    description: "Set the provider that proves requests come from this web app: Appwrite's proof-of-work challenge, or a captcha. The app answers the challenge or solves the captcha, exchanges it for an integrity token, and sends that with each request. The integrity policy decides whether requests without one are rejected. New web platforms have no provider, so they cannot get a token until one is set; pass null to remove it again.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformWeb")],
    serve: Php,
);
