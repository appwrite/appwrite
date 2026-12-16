//! The `oAuthProviders` config (`app/config/oAuthProviders.php`): every provider the OAuth2
//! routes accept, in the config's order, with the name its errors carry and the PHP class that
//! talks to it. A test reads the PHP file, so a provider added there fails here until it is
//! listed.

/// One provider of `oAuthProviders`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Definition {
    /// The key: the `provider` path param, and the prefix of its `oAuthProviders` attributes.
    pub key: &'static str,
    /// `name`.
    pub name: &'static str,
    /// `mock`: a stand-in for the e2e suites, left out of the SDKs' enum.
    pub mock: bool,
    /// The last segment of `class` (`Appwrite\Auth\OAuth2\<class>`).
    pub class: &'static str,
}

/// The providers, in the config's order.
pub(crate) const PROVIDERS: &[Definition] = &[
    Definition { key: "amazon", name: "Amazon", mock: false, class: "Amazon" },
    Definition { key: "apple", name: "Apple", mock: false, class: "Apple" },
    Definition { key: "appwrite", name: "Appwrite", mock: false, class: "Appwrite" },
    Definition { key: "atlassian", name: "Atlassian", mock: false, class: "Atlassian" },
    Definition { key: "auth0", name: "Auth0", mock: false, class: "Auth0" },
    Definition { key: "authentik", name: "Authentik", mock: false, class: "Authentik" },
    Definition { key: "autodesk", name: "Autodesk", mock: false, class: "Autodesk" },
    Definition { key: "bird", name: "Bird", mock: false, class: "Bird" },
    Definition { key: "bitbucket", name: "BitBucket", mock: false, class: "Bitbucket" },
    Definition { key: "bitly", name: "Bitly", mock: false, class: "Bitly" },
    Definition { key: "box", name: "Box", mock: false, class: "Box" },
    Definition { key: "clerk", name: "Clerk", mock: false, class: "Clerk" },
    Definition { key: "cloudflare", name: "Cloudflare", mock: false, class: "Cloudflare" },
    Definition { key: "dailymotion", name: "Dailymotion", mock: false, class: "Dailymotion" },
    Definition { key: "discord", name: "Discord", mock: false, class: "Discord" },
    Definition { key: "disqus", name: "Disqus", mock: false, class: "Disqus" },
    Definition { key: "dropbox", name: "Dropbox", mock: false, class: "Dropbox" },
    Definition { key: "etsy", name: "Etsy", mock: false, class: "Etsy" },
    Definition { key: "facebook", name: "Facebook", mock: false, class: "Facebook" },
    Definition { key: "figma", name: "Figma", mock: false, class: "Figma" },
    Definition { key: "fusionauth", name: "FusionAuth", mock: false, class: "FusionAuth" },
    Definition { key: "github", name: "GitHub", mock: false, class: "Github" },
    Definition { key: "gitlab", name: "GitLab", mock: false, class: "Gitlab" },
    Definition { key: "google", name: "Google", mock: false, class: "Google" },
    Definition { key: "huggingface", name: "Hugging Face", mock: false, class: "HuggingFace" },
    Definition { key: "instagram", name: "Instagram", mock: false, class: "Instagram" },
    Definition { key: "kakao", name: "Kakao", mock: false, class: "Kakao" },
    Definition { key: "keycloak", name: "Keycloak", mock: false, class: "Keycloak" },
    Definition { key: "kick", name: "Kick", mock: false, class: "Kick" },
    Definition { key: "line", name: "LINE", mock: false, class: "Line" },
    Definition { key: "linear", name: "Linear", mock: false, class: "Linear" },
    Definition { key: "linkedin", name: "LinkedIn", mock: false, class: "Linkedin" },
    Definition { key: "microsoft", name: "Microsoft", mock: false, class: "Microsoft" },
    Definition { key: "naver", name: "Naver", mock: false, class: "Naver" },
    Definition { key: "netlify", name: "Netlify", mock: false, class: "Netlify" },
    Definition { key: "notion", name: "Notion", mock: false, class: "Notion" },
    Definition { key: "oidc", name: "OpenID Connect", mock: false, class: "Oidc" },
    Definition { key: "okta", name: "Okta", mock: false, class: "Okta" },
    Definition { key: "patreon", name: "Patreon", mock: false, class: "Patreon" },
    Definition { key: "paypal", name: "PayPal", mock: false, class: "Paypal" },
    Definition { key: "paypalSandbox", name: "PayPal Sandbox", mock: false, class: "PaypalSandbox" },
    Definition { key: "podio", name: "Podio", mock: false, class: "Podio" },
    Definition { key: "railway", name: "Railway", mock: false, class: "Railway" },
    Definition { key: "reddit", name: "Reddit", mock: false, class: "Reddit" },
    Definition { key: "resend", name: "Resend", mock: false, class: "Resend" },
    Definition { key: "roblox", name: "Roblox", mock: false, class: "Roblox" },
    Definition { key: "salesforce", name: "Salesforce", mock: false, class: "Salesforce" },
    Definition { key: "slack", name: "Slack", mock: false, class: "Slack" },
    Definition { key: "spotify", name: "Spotify", mock: false, class: "Spotify" },
    Definition { key: "strava", name: "Strava", mock: false, class: "Strava" },
    Definition { key: "stripe", name: "Stripe", mock: false, class: "Stripe" },
    Definition { key: "supabase", name: "Supabase", mock: false, class: "Supabase" },
    Definition { key: "tiktok", name: "TikTok", mock: false, class: "TikTok" },
    Definition { key: "tradeshift", name: "Tradeshift", mock: false, class: "Tradeshift" },
    Definition { key: "tradeshiftBox", name: "Tradeshift Sandbox", mock: false, class: "TradeshiftBox" },
    Definition { key: "twitch", name: "Twitch", mock: false, class: "Twitch" },
    Definition { key: "vercel", name: "Vercel", mock: false, class: "Vercel" },
    Definition { key: "vipps", name: "Vipps MobilePay", mock: false, class: "Vipps" },
    Definition { key: "vippsSandbox", name: "Vipps MobilePay Sandbox", mock: false, class: "VippsSandbox" },
    Definition { key: "vk", name: "VK", mock: false, class: "VK" },
    Definition { key: "webflow", name: "Webflow", mock: false, class: "Webflow" },
    Definition { key: "wordpress", name: "WordPress", mock: false, class: "Wordpress" },
    Definition { key: "workos", name: "WorkOS", mock: false, class: "WorkOS" },
    Definition { key: "x", name: "X", mock: false, class: "X" },
    Definition { key: "yahoo", name: "Yahoo", mock: false, class: "Yahoo" },
    Definition { key: "yammer", name: "Yammer", mock: false, class: "Yammer" },
    Definition { key: "yandex", name: "Yandex", mock: false, class: "Yandex" },
    Definition { key: "zoho", name: "Zoho", mock: false, class: "Zoho" },
    Definition { key: "zoom", name: "Zoom", mock: false, class: "Zoom" },
    Definition { key: "mock", name: "Mock", mock: true, class: "Mock" },
    Definition { key: "mock-unverified", name: "MockUnverified", mock: true, class: "MockUnverified" },
    Definition { key: "mock-no-email", name: "MockNoEmail", mock: true, class: "MockNoEmail" },
    Definition { key: "mock-link-only", name: "MockLinkOnly", mock: true, class: "MockLinkOnly" },
];

/// `Config::getParam('oAuthProviders')[$provider]`: `None` for a key the config does not list.
pub(crate) fn definition(key: &str) -> Option<&'static Definition> {
    PROVIDERS.iter().find(|definition| definition.key == key)
}

/// `\array_keys(Config::getParam('oAuthProviders'))`: the `provider` param's whitelist.
pub(crate) fn keys() -> Vec<&'static str> {
    PROVIDERS.iter().map(|definition| definition.key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of `'field' => ...` in a provider's entry: a quoted string, or a bare word.
    fn field(body: &str, field: &str) -> String {
        let marker = format!("'{field}' => ");
        let rest = body.split_once(&marker).map(|(_, rest)| rest).unwrap_or_else(|| panic!("{field} in {body}"));
        match rest.strip_prefix('\'') {
            Some(quoted) => quoted.split_once('\'').unwrap().0.replace("\\\\", "\\"),
            None => rest.split_once(',').unwrap().0.trim().to_owned(),
        }
    }

    #[test]
    fn the_providers_are_php_s() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/oAuthProviders.php");
        let source = std::fs::read_to_string(path).unwrap();
        let body = source.split_once("return [").unwrap().1;
        let mut php = Vec::new();
        // Each entry opens at four spaces of indentation: `    'key' => [`.
        for entry in body.split("\n    '").skip(1) {
            let (key, rest) = entry.split_once("' => [").unwrap();
            let entry = rest.split_once("\n    ],").unwrap().0;
            let class = field(entry, "class");
            php.push(Definition {
                key: Box::leak(key.to_owned().into_boxed_str()),
                name: Box::leak(field(entry, "name").into_boxed_str()),
                mock: field(entry, "mock") == "true",
                class: Box::leak(class.rsplit('\\').next().unwrap().to_owned().into_boxed_str()),
            });
        }
        assert_eq!(PROVIDERS, php.as_slice());
    }

    #[test]
    fn every_ported_provider_is_listed() {
        for key in super::super::PORTED {
            assert!(definition(key).is_some(), "{key}");
        }
    }
}
