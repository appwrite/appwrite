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
    /// `console`: Console login only, left out of project Auth and the SDKs' enum.
    pub console: bool,
    /// The last segment of `class` (`Appwrite\Auth\OAuth2\<class>`).
    pub class: &'static str,
}

/// The providers, in the config's order.
pub(crate) const PROVIDERS: &[Definition] = &[
    Definition { key: "amazon", name: "Amazon", mock: false, console: false, class: "Amazon" },
    Definition { key: "apple", name: "Apple", mock: false, console: false, class: "Apple" },
    Definition { key: "appwrite", name: "Appwrite", mock: false, console: false, class: "Appwrite" },
    Definition { key: "atlassian", name: "Atlassian", mock: false, console: false, class: "Atlassian" },
    Definition { key: "auth0", name: "Auth0", mock: false, console: false, class: "Auth0" },
    Definition { key: "authentik", name: "Authentik", mock: false, console: false, class: "Authentik" },
    Definition { key: "autodesk", name: "Autodesk", mock: false, console: false, class: "Autodesk" },
    Definition { key: "bird", name: "Bird", mock: false, console: false, class: "Bird" },
    Definition { key: "bitbucket", name: "BitBucket", mock: false, console: false, class: "Bitbucket" },
    Definition { key: "bitly", name: "Bitly", mock: false, console: false, class: "Bitly" },
    Definition { key: "box", name: "Box", mock: false, console: false, class: "Box" },
    Definition { key: "chatgpt", name: "ChatGPT", mock: false, console: true, class: "ChatGPT" },
    Definition { key: "clerk", name: "Clerk", mock: false, console: false, class: "Clerk" },
    Definition { key: "cloudflare", name: "Cloudflare", mock: false, console: false, class: "Cloudflare" },
    Definition { key: "dailymotion", name: "Dailymotion", mock: false, console: false, class: "Dailymotion" },
    Definition { key: "discord", name: "Discord", mock: false, console: false, class: "Discord" },
    Definition { key: "disqus", name: "Disqus", mock: false, console: false, class: "Disqus" },
    Definition { key: "dropbox", name: "Dropbox", mock: false, console: false, class: "Dropbox" },
    Definition { key: "etsy", name: "Etsy", mock: false, console: false, class: "Etsy" },
    Definition { key: "facebook", name: "Facebook", mock: false, console: false, class: "Facebook" },
    Definition { key: "figma", name: "Figma", mock: false, console: false, class: "Figma" },
    Definition { key: "fusionauth", name: "FusionAuth", mock: false, console: false, class: "FusionAuth" },
    Definition { key: "github", name: "GitHub", mock: false, console: false, class: "Github" },
    Definition { key: "gitlab", name: "GitLab", mock: false, console: false, class: "Gitlab" },
    Definition { key: "google", name: "Google", mock: false, console: false, class: "Google" },
    Definition { key: "huggingface", name: "Hugging Face", mock: false, console: false, class: "HuggingFace" },
    Definition { key: "instagram", name: "Instagram", mock: false, console: false, class: "Instagram" },
    Definition { key: "kakao", name: "Kakao", mock: false, console: false, class: "Kakao" },
    Definition { key: "keycloak", name: "Keycloak", mock: false, console: false, class: "Keycloak" },
    Definition { key: "kick", name: "Kick", mock: false, console: false, class: "Kick" },
    Definition { key: "line", name: "LINE", mock: false, console: false, class: "Line" },
    Definition { key: "linear", name: "Linear", mock: false, console: false, class: "Linear" },
    Definition { key: "linkedin", name: "LinkedIn", mock: false, console: false, class: "Linkedin" },
    Definition { key: "microsoft", name: "Microsoft", mock: false, console: false, class: "Microsoft" },
    Definition { key: "naver", name: "Naver", mock: false, console: false, class: "Naver" },
    Definition { key: "netlify", name: "Netlify", mock: false, console: false, class: "Netlify" },
    Definition { key: "notion", name: "Notion", mock: false, console: false, class: "Notion" },
    Definition { key: "oidc", name: "OpenID Connect", mock: false, console: false, class: "Oidc" },
    Definition { key: "okta", name: "Okta", mock: false, console: false, class: "Okta" },
    Definition { key: "patreon", name: "Patreon", mock: false, console: false, class: "Patreon" },
    Definition { key: "paypal", name: "PayPal", mock: false, console: false, class: "Paypal" },
    Definition { key: "paypalSandbox", name: "PayPal Sandbox", mock: false, console: false, class: "PaypalSandbox" },
    Definition { key: "podio", name: "Podio", mock: false, console: false, class: "Podio" },
    Definition { key: "railway", name: "Railway", mock: false, console: false, class: "Railway" },
    Definition { key: "reddit", name: "Reddit", mock: false, console: false, class: "Reddit" },
    Definition { key: "resend", name: "Resend", mock: false, console: false, class: "Resend" },
    Definition { key: "roblox", name: "Roblox", mock: false, console: false, class: "Roblox" },
    Definition { key: "salesforce", name: "Salesforce", mock: false, console: false, class: "Salesforce" },
    Definition { key: "slack", name: "Slack", mock: false, console: false, class: "Slack" },
    Definition { key: "spotify", name: "Spotify", mock: false, console: false, class: "Spotify" },
    Definition { key: "strava", name: "Strava", mock: false, console: false, class: "Strava" },
    Definition { key: "stripe", name: "Stripe", mock: false, console: false, class: "Stripe" },
    Definition { key: "supabase", name: "Supabase", mock: false, console: false, class: "Supabase" },
    Definition { key: "tiktok", name: "TikTok", mock: false, console: false, class: "TikTok" },
    Definition { key: "tradeshift", name: "Tradeshift", mock: false, console: false, class: "Tradeshift" },
    Definition {
        key: "tradeshiftBox",
        name: "Tradeshift Sandbox",
        mock: false,
        console: false,
        class: "TradeshiftBox",
    },
    Definition { key: "twitch", name: "Twitch", mock: false, console: false, class: "Twitch" },
    Definition { key: "vercel", name: "Vercel", mock: false, console: false, class: "Vercel" },
    Definition { key: "vipps", name: "Vipps MobilePay", mock: false, console: false, class: "Vipps" },
    Definition {
        key: "vippsSandbox",
        name: "Vipps MobilePay Sandbox",
        mock: false,
        console: false,
        class: "VippsSandbox",
    },
    Definition { key: "vk", name: "VK", mock: false, console: false, class: "VK" },
    Definition { key: "webflow", name: "Webflow", mock: false, console: false, class: "Webflow" },
    Definition { key: "wordpress", name: "WordPress", mock: false, console: false, class: "Wordpress" },
    Definition { key: "workos", name: "WorkOS", mock: false, console: false, class: "WorkOS" },
    Definition { key: "x", name: "X", mock: false, console: false, class: "X" },
    Definition { key: "yahoo", name: "Yahoo", mock: false, console: false, class: "Yahoo" },
    Definition { key: "yammer", name: "Yammer", mock: false, console: false, class: "Yammer" },
    Definition { key: "yandex", name: "Yandex", mock: false, console: false, class: "Yandex" },
    Definition { key: "zoho", name: "Zoho", mock: false, console: false, class: "Zoho" },
    Definition { key: "zoom", name: "Zoom", mock: false, console: false, class: "Zoom" },
    Definition { key: "mock", name: "Mock", mock: true, console: false, class: "Mock" },
    Definition { key: "mock-unverified", name: "MockUnverified", mock: true, console: false, class: "MockUnverified" },
    Definition { key: "mock-no-email", name: "MockNoEmail", mock: true, console: false, class: "MockNoEmail" },
    Definition { key: "mock-link-only", name: "MockLinkOnly", mock: true, console: false, class: "MockLinkOnly" },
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

    #[test]
    fn the_providers_are_php_s() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/oAuthProviders.json");
        let source = std::fs::read_to_string(path).unwrap();
        let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&source).unwrap();
        let mut config = Vec::new();
        for (key, entry) in map {
            let class = entry["class"].as_str().unwrap();
            config.push(Definition {
                key: Box::leak(key.into_boxed_str()),
                name: Box::leak(entry["name"].as_str().unwrap().to_owned().into_boxed_str()),
                mock: entry["mock"].as_bool().unwrap(),
                console: entry["console"].as_bool().unwrap_or(false),
                class: Box::leak(class.rsplit('\\').next().unwrap().to_owned().into_boxed_str()),
            });
        }
        assert_eq!(PROVIDERS, config.as_slice());
    }

    #[test]
    fn every_ported_provider_is_listed() {
        for key in super::super::PORTED {
            assert!(definition(key).is_some(), "{key}");
        }
    }
}
