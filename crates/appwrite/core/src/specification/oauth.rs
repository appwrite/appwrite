//! OAuth provider response contracts. Provider order, list union order and provider
//! identifiers are distinct parts of the SDK contract.
use super::{Model, Models};
use serde_json::{Value, json};

fn provider(title: &str, ids: Value) -> Model {
    let mut model = Model::named(title);
    // The existing SDK uses GitHub as its generic ID example except for Apple.
    let example = if ids == "apple" { "apple" } else { "github" };
    model.conditions.insert("$id".into(), ids);
    model.required("$id", "string", "OAuth2 provider ID.", "", example);
    model.required("enabled", "boolean", "OAuth2 provider is active and can be used to create sessions.", false, false);
    model
}

fn client_id(model: &mut Model, description: &str, example: &str) {
    model.required("clientId", "string", description, "", example);
}

fn client_secret(model: &mut Model, description: &str, example: &str) {
    model.required("clientSecret", "string", description, "", example);
    model.rules["clientSecret"]["format"] = "password".into();
}

fn prompt(model: &mut Model, description: &str, values: Value, default: Value, example: Value) {
    model.required("prompt", "enum", description, default, example);
    model.rules["prompt"]["array"] = true.into();
    model.rules["prompt"]["enum"] = values;
}

fn provider_list() -> Model {
    let mut model = Model::named("OAuth2 Providers List");
    model.required("total", "integer", "Total number of OAuth2 providers in the given project.", 0, 5);
    model.required(
        "providers",
        json!([
            "oAuth2Github",
            "oAuth2Discord",
            "oAuth2Figma",
            "oAuth2Dropbox",
            "oAuth2Dailymotion",
            "oAuth2Bitbucket",
            "oAuth2Bitly",
            "oAuth2Box",
            "oAuth2Autodesk",
            "oAuth2Google",
            "oAuth2Zoom",
            "oAuth2Zoho",
            "oAuth2Yandex",
            "oAuth2X",
            "oAuth2WordPress",
            "oAuth2Webflow",
            "oAuth2Twitch",
            "oAuth2Stripe",
            "oAuth2Spotify",
            "oAuth2Slack",
            "oAuth2Podio",
            "oAuth2Notion",
            "oAuth2Salesforce",
            "oAuth2Yahoo",
            "oAuth2Linkedin",
            "oAuth2Disqus",
            "oAuth2Amazon",
            "oAuth2Etsy",
            "oAuth2Facebook",
            "oAuth2Tradeshift",
            "oAuth2Paypal",
            "oAuth2Gitlab",
            "oAuth2Appwrite",
            "oAuth2Authentik",
            "oAuth2Auth0",
            "oAuth2FusionAuth",
            "oAuth2Keycloak",
            "oAuth2Oidc",
            "oAuth2Apple",
            "oAuth2Okta",
            "oAuth2Kick",
            "oAuth2Microsoft",
            "oAuth2HuggingFace",
            "oAuth2Instagram",
            "oAuth2Patreon",
            "oAuth2Strava",
            "oAuth2VK",
            "oAuth2Netlify",
            "oAuth2Clerk",
            "oAuth2Supabase",
            "oAuth2Railway",
            "oAuth2Reddit",
            "oAuth2Vercel",
            "oAuth2Atlassian",
            "oAuth2Line",
            "oAuth2Linear",
            "oAuth2Roblox",
            "oAuth2WorkOS",
            "oAuth2Resend",
            "oAuth2Bird",
            "oAuth2Cloudflare",
            "oAuth2TikTok",
            "oAuth2Kakao",
            "oAuth2Naver",
            "oAuth2Vipps",
        ]),
        "List of OAuth2 providers.",
        json!([]),
        "",
    );
    model.rules["providers"]["array"] = json!(true);
    model
}

pub fn register_oauth_models(models: &mut Models) {
    let mut model = provider("OAuth2GitHub", json!("github"));
    client_id(
        &mut model,
        "GitHub OAuth2 client ID. For GitHub Apps, use the \"App ID\" when both an App ID and client ID are available.",
        "e4d87900000000540733",
    );
    client_secret(&mut model, "GitHub OAuth2 client secret.", "5e07c00000000000000000000000000000198bcc");
    prompt(&mut model, "GitHub OAuth2 prompt values.", json!(["select_account"]), json!([]), json!(["select_account"]));
    models.insert("oAuth2Github".into(), model);

    let mut model = provider("OAuth2Discord", json!("discord"));
    client_id(&mut model, "Discord OAuth2 client ID.", "950722000000343754");
    client_secret(&mut model, "Discord OAuth2 client secret.", "YmPXnM000000000000000000002zFg5D");
    prompt(&mut model, "Discord OAuth2 prompt values.", json!(["none", "consent"]), json!([]), json!(["none"]));
    models.insert("oAuth2Discord".into(), model);

    let mut model = provider("OAuth2Figma", json!("figma"));
    client_id(&mut model, "Figma OAuth2 client ID.", "byay5H0000000000VtiI40");
    client_secret(&mut model, "Figma OAuth2 client secret.", "yEpOYn0000000000000000004iIsU5");
    models.insert("oAuth2Figma".into(), model);

    let mut model = provider("OAuth2Dropbox", json!("dropbox"));
    model.required("appKey", "string", "Dropbox OAuth2 app key.", "", "jl000000000009t");
    model.required("appSecret", "string", "Dropbox OAuth2 app secret.", "", "g200000000000vw");
    model.rules["appSecret"]["format"] = json!("password");
    models.insert("oAuth2Dropbox".into(), model);

    let mut model = provider("OAuth2Dailymotion", json!("dailymotion"));
    model.required("apiKey", "string", "Dailymotion OAuth2 API key.", "", "07a9000000000000067f");
    model.required(
        "apiSecret",
        "string",
        "Dailymotion OAuth2 API secret.",
        "",
        "a399a90000000000000000000000000000d90639",
    );
    model.rules["apiSecret"]["format"] = json!("password");
    models.insert("oAuth2Dailymotion".into(), model);

    let mut model = provider("OAuth2Bitbucket", json!("bitbucket"));
    model.required("key", "string", "Bitbucket OAuth2 key.", "", "Knt70000000000ByRc");
    model.required("secret", "string", "Bitbucket OAuth2 secret.", "", "NMfLZJ00000000000000000000TLQdDx");
    model.rules["secret"]["format"] = json!("password");
    models.insert("oAuth2Bitbucket".into(), model);

    let mut model = provider("OAuth2Bitly", json!("bitly"));
    client_id(&mut model, "Bitly OAuth2 client ID.", "d95151000000000000000000000000000067af9b");
    client_secret(&mut model, "Bitly OAuth2 client secret.", "a13e250000000000000000000000000000d73095");
    models.insert("oAuth2Bitly".into(), model);

    let mut model = provider("OAuth2Box", json!("box"));
    client_id(&mut model, "Box OAuth2 client ID.", "deglcs00000000000000000000x2og6y");
    client_secret(&mut model, "Box OAuth2 client secret.", "OKM1f100000000000000000000eshEif");
    models.insert("oAuth2Box".into(), model);

    let mut model = provider("OAuth2Autodesk", json!("autodesk"));
    client_id(&mut model, "Autodesk OAuth2 client ID.", "5zw90v00000000000000000000kVYXN7");
    client_secret(&mut model, "Autodesk OAuth2 client secret.", "7I000000000000MW");
    models.insert("oAuth2Autodesk".into(), model);

    let mut model = provider("OAuth2Google", json!("google"));
    client_id(
        &mut model,
        "Google OAuth2 client ID.",
        "120000000095-92ifjb00000000000000000000g7ijfb.apps.googleusercontent.com",
    );
    client_secret(&mut model, "Google OAuth2 client secret.", "GOCSPX-2k8gsR0000000000000000VNahJj");
    prompt(
        &mut model,
        "Google OAuth2 prompt values.",
        json!(["none", "consent", "select_account"]),
        json!(["consent"]),
        json!(["consent"]),
    );
    model.required("nativeEnabled", "boolean", "Native Google sign-in is active and can be used to create sessions from an ID token. Independent of enabled, which only controls the browser-based flow.", false, false);
    model.required(
        "nativeClientIds",
        "string",
        "Additional OAuth2 client IDs accepted as ID token audiences for native sign-in, next to the client ID.",
        json!([]),
        json!(["YOUR_ANDROID_CLIENT_ID.apps.googleusercontent.com"]),
    );
    model.rules["nativeClientIds"]["array"] = json!(true);
    models.insert("oAuth2Google".into(), model);

    let mut model = provider("OAuth2Zoom", json!("zoom"));
    client_id(&mut model, "Zoom OAuth2 client ID.", "QMAC00000000000000w0AQ");
    client_secret(&mut model, "Zoom OAuth2 client secret.", "GAWsG4000000000000000000007U01ON");
    models.insert("oAuth2Zoom".into(), model);

    let mut model = provider("OAuth2Zoho", json!("zoho"));
    client_id(&mut model, "Zoho OAuth2 client ID.", "1000.83C178000000000000000000RPNX0B");
    client_secret(&mut model, "Zoho OAuth2 client secret.", "fb5cac000000000000000000000000000000a68f6e");
    prompt(&mut model, "Zoho OAuth2 prompt values.", json!(["consent"]), json!([]), json!(["consent"]));
    models.insert("oAuth2Zoho".into(), model);

    let mut model = provider("OAuth2Yandex", json!("yandex"));
    client_id(&mut model, "Yandex OAuth2 client ID.", "6a8a6a0000000000000000000091483c");
    client_secret(&mut model, "Yandex OAuth2 client secret.", "bbf98500000000000000000000c75a63");
    models.insert("oAuth2Yandex".into(), model);

    let mut model = provider("OAuth2X", json!("x"));
    model.required("customerKey", "string", "X OAuth2 customer key.", "", "slzZV0000000000000NFLaWT");
    model.required(
        "secretKey",
        "string",
        "X OAuth2 secret key.",
        "",
        "tkEPkp00000000000000000000000000000000000000FTxbI9",
    );
    model.rules["secretKey"]["format"] = json!("password");
    models.insert("oAuth2X".into(), model);

    let mut model = provider("OAuth2WordPress", json!("wordpress"));
    client_id(&mut model, "WordPress OAuth2 client ID.", "130005");
    client_secret(
        &mut model,
        "WordPress OAuth2 client secret.",
        "PlBfJS0000000000000000000000000000000000000000000000000000EdUZJk",
    );
    models.insert("oAuth2WordPress".into(), model);

    let mut model = provider("OAuth2Webflow", json!("webflow"));
    client_id(
        &mut model,
        "Webflow OAuth2 client ID.",
        "8bb20000000000000000000000000000000000000000000000000000000040dd",
    );
    client_secret(
        &mut model,
        "Webflow OAuth2 client secret.",
        "59bf00000000000000000000000000000000000000000000000000000000fe59",
    );
    models.insert("oAuth2Webflow".into(), model);

    let mut model = provider("OAuth2Twitch", json!("twitch"));
    client_id(&mut model, "Twitch OAuth2 client ID.", "vvi0in000000000000000000ikmt9p");
    client_secret(&mut model, "Twitch OAuth2 client secret.", "pmapue000000000000000000zylw3v");
    models.insert("oAuth2Twitch".into(), model);

    let mut model = provider("OAuth2Stripe", json!("stripe"));
    client_id(&mut model, "Stripe OAuth2 client ID.", "ca_UKibXX0000000000000000000006byvR");
    model.required(
        "apiSecretKey",
        "string",
        "Stripe OAuth2 API secret key.",
        "",
        "sk_51SfOd000000000000000000000000000000000000000000000000000000000000000000000000000000000000000QGWYfp",
    );
    model.rules["apiSecretKey"]["format"] = json!("password");
    models.insert("oAuth2Stripe".into(), model);

    let mut model = provider("OAuth2Spotify", json!("spotify"));
    client_id(&mut model, "Spotify OAuth2 client ID.", "6ec271000000000000000000009beace");
    client_secret(&mut model, "Spotify OAuth2 client secret.", "db068a000000000000000000008b5b9f");
    models.insert("oAuth2Spotify".into(), model);

    let mut model = provider("OAuth2Slack", json!("slack"));
    client_id(&mut model, "Slack OAuth2 client ID.", "23000000089.15000000000023");
    client_secret(&mut model, "Slack OAuth2 client secret.", "81656000000000000000000000f3d2fd");
    models.insert("oAuth2Slack".into(), model);

    let mut model = provider("OAuth2Podio", json!("podio"));
    client_id(&mut model, "Podio OAuth2 client ID.", "appwrite-oauth-test-app");
    client_secret(
        &mut model,
        "Podio OAuth2 client secret.",
        "Rn247T0000000000000000000000000000000000000000000000000000W2zWTN",
    );
    models.insert("oAuth2Podio".into(), model);

    let mut model = provider("OAuth2Notion", json!("notion"));
    model.required("oauthClientId", "string", "Notion OAuth2 client ID.", "", "341d8700-0000-0000-0000-000000446ee3");
    model.required(
        "oauthClientSecret",
        "string",
        "Notion OAuth2 client secret.",
        "",
        "secret_dLUr4b000000000000000000000000000000lFHAa9",
    );
    model.rules["oauthClientSecret"]["format"] = json!("password");
    models.insert("oAuth2Notion".into(), model);

    let mut model = provider("OAuth2Salesforce", json!("salesforce"));
    model.required(
        "customerKey",
        "string",
        "Salesforce OAuth2 consumer key.",
        "",
        "3MVG9I0000000000000000000000000000000000000000000000000000000000000000000000000C5Aejq",
    );
    model.required("customerSecret", "string", "Salesforce OAuth2 consumer secret.", "", "3w000000000000e2");
    model.rules["customerSecret"]["format"] = json!("password");
    prompt(&mut model, "Salesforce OAuth2 prompt values.", json!(["login", "consent"]), json!([]), json!(["login"]));
    models.insert("oAuth2Salesforce".into(), model);

    let mut model = provider("OAuth2Yahoo", json!("yahoo"));
    client_id(
        &mut model,
        "Yahoo OAuth2 client ID.",
        "dj0yJm000000000000000000000000000000000000000000000000000000000000000000000000000000000000Z4PWRm",
    );
    client_secret(&mut model, "Yahoo OAuth2 client secret.", "cf978f0000000000000000000000000000c5e2e9");
    models.insert("oAuth2Yahoo".into(), model);

    let mut model = provider("OAuth2Cloudflare", json!("cloudflare"));
    client_id(&mut model, "Cloudflare OAuth2 client ID.", "4b866000000000000000000000c9e4e2");
    client_secret(
        &mut model,
        "Cloudflare OAuth2 client secret.",
        "cfoc_5Q6YRl0000000000000000000000000000000000003d214f",
    );
    models.insert("oAuth2Cloudflare".into(), model);

    let mut model = provider("OAuth2HuggingFace", json!("huggingface"));
    client_id(&mut model, "Hugging Face OAuth2 client ID.", "2ab9cff9-d711-40ad-a91e-b08a49c42d24");
    client_secret(
        &mut model,
        "Hugging Face OAuth2 client secret.",
        "oauth_app_secret_wcLhRtl000000000000000000000xbNdLt",
    );
    models.insert("oAuth2HuggingFace".into(), model);

    let mut model = provider("OAuth2Instagram", json!("instagram"));
    client_id(&mut model, "Instagram OAuth2 client ID.", "00000000000000000000000000000000");
    client_secret(&mut model, "Instagram OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2Instagram".into(), model);

    let mut model = provider("OAuth2Patreon", json!("patreon"));
    client_id(&mut model, "Patreon OAuth2 client ID.", "00000000000000000000000000000000");
    client_secret(&mut model, "Patreon OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2Patreon".into(), model);

    let mut model = provider("OAuth2Strava", json!("strava"));
    client_id(&mut model, "Strava OAuth2 client ID.", "00000000000000000000000000000000");
    client_secret(&mut model, "Strava OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2Strava".into(), model);

    let mut model = provider("OAuth2VK", json!("vk"));
    client_id(&mut model, "VK OAuth2 client ID.", "00000000000000000000000000000000");
    client_secret(&mut model, "VK OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2VK".into(), model);

    let mut model = provider("OAuth2Netlify", json!("netlify"));
    client_id(&mut model, "Netlify OAuth2 client ID.", "00000000000000000000000000000000");
    client_secret(&mut model, "Netlify OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2Netlify".into(), model);

    let mut model = provider("OAuth2Clerk", json!("clerk"));
    client_id(&mut model, "Clerk OAuth2 client ID.", "0000000000000000");
    client_secret(&mut model, "Clerk OAuth2 client secret.", "00000000000000000000000000000000");
    model.required("endpoint", "string", "Clerk Frontend API domain.", "", "clerk.example.com");
    models.insert("oAuth2Clerk".into(), model);

    let mut model = provider("OAuth2Supabase", json!("supabase"));
    client_id(&mut model, "Supabase OAuth2 client ID.", "00000000-0000-0000-0000-000000000000");
    client_secret(&mut model, "Supabase OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2Supabase".into(), model);

    let mut model = provider("OAuth2Railway", json!("railway"));
    client_id(&mut model, "Railway OAuth2 client ID.", "00000000000000000000000000000000");
    client_secret(&mut model, "Railway OAuth2 client secret.", "00000000000000000000000000000000");
    models.insert("oAuth2Railway".into(), model);

    let mut model = provider("OAuth2Reddit", json!("reddit"));
    client_id(&mut model, "Reddit OAuth2 client ID.", "aBcD0000000000000000aB");
    client_secret(&mut model, "Reddit OAuth2 client secret.", "xYz00000000000000000000000000a");
    models.insert("oAuth2Reddit".into(), model);

    let mut model = provider("OAuth2Vercel", json!("vercel"));
    client_id(&mut model, "Vercel OAuth2 client ID.", "cl_0000000000000000000000000000000");
    client_secret(&mut model, "Vercel OAuth2 client secret.", "vc_0000000000000000000000000000000000000000000000");
    models.insert("oAuth2Vercel".into(), model);

    let mut model = provider("OAuth2Atlassian", json!("atlassian"));
    client_id(&mut model, "Atlassian OAuth2 client ID.", "uQ7mZ3s0000000000000000000000000");
    client_secret(
        &mut model,
        "Atlassian OAuth2 client secret.",
        "ATOA0000000000000000000000000000000000000000000000000000000000000000000000",
    );
    models.insert("oAuth2Atlassian".into(), model);

    let mut model = provider("OAuth2Line", json!("line"));
    client_id(&mut model, "LINE OAuth2 client ID.", "1650000000");
    client_secret(&mut model, "LINE OAuth2 client secret.", "a1b2c3d4e5f600000000000000000000");
    models.insert("oAuth2Line".into(), model);

    let mut model = provider("OAuth2Linear", json!("linear"));
    client_id(&mut model, "Linear OAuth2 client ID.", "5e1c0000000000000000000000000000");
    client_secret(&mut model, "Linear OAuth2 client secret.", "9f8e7d6c5b4a00000000000000000000");
    models.insert("oAuth2Linear".into(), model);

    let mut model = provider("OAuth2Roblox", json!("roblox"));
    client_id(&mut model, "Roblox OAuth2 client ID.", "1234567890123456789");
    client_secret(
        &mut model,
        "Roblox OAuth2 client secret.",
        "RBX-0000000000000000000000000000000000000000000000000000000000000000000000",
    );
    models.insert("oAuth2Roblox".into(), model);

    let mut model = provider("OAuth2WorkOS", json!("workos"));
    client_id(&mut model, "WorkOS OAuth2 client ID.", "client_01H0000000000000000000000");
    client_secret(
        &mut model,
        "WorkOS OAuth2 client secret.",
        "wos0000000000000000000000000000000000000000000000000000000000000",
    );
    models.insert("oAuth2WorkOS".into(), model);

    let mut model = provider("OAuth2Linkedin", json!("linkedin"));
    client_id(&mut model, "LinkedIn OAuth2 client ID.", "770000000000dv");
    model.required(
        "primaryClientSecret",
        "string",
        "LinkedIn OAuth2 primary client secret.",
        "",
        "WPL_AP1.2Bf0000000000000./HtlYw==",
    );
    model.rules["primaryClientSecret"]["format"] = json!("password");
    models.insert("oAuth2Linkedin".into(), model);

    let mut model = provider("OAuth2Disqus", json!("disqus"));
    model.required(
        "publicKey",
        "string",
        "Disqus OAuth2 public key.",
        "",
        "cgegH70000000000000000000000000000000000000000000000000000Hr1nYX",
    );
    model.required(
        "secretKey",
        "string",
        "Disqus OAuth2 secret key.",
        "",
        "W7Bykj00000000000000000000000000000000000000000000000000003o43w9",
    );
    model.rules["secretKey"]["format"] = json!("password");
    models.insert("oAuth2Disqus".into(), model);

    let mut model = provider("OAuth2Amazon", json!("amazon"));
    client_id(&mut model, "Amazon OAuth2 client ID.", "amzn1.application-oa2-client.87400c00000000000000000000063d5b2");
    client_secret(
        &mut model,
        "Amazon OAuth2 client secret.",
        "79ffe4000000000000000000000000000000000000000000000000000002de55",
    );
    models.insert("oAuth2Amazon".into(), model);

    let mut model = provider("OAuth2Etsy", json!("etsy"));
    model.required("keyString", "string", "Etsy OAuth2 keystring.", "", "nsgzxh0000000000008j85a2");
    model.required("sharedSecret", "string", "Etsy OAuth2 shared secret.", "", "tp000000ru");
    model.rules["sharedSecret"]["format"] = json!("password");
    models.insert("oAuth2Etsy".into(), model);

    let mut model = provider("OAuth2Facebook", json!("facebook"));
    model.required("appId", "string", "Facebook OAuth2 app ID.", "", "260600000007694");
    model.required("appSecret", "string", "Facebook OAuth2 app secret.", "", "2d0b2800000000000000000000d38af4");
    model.rules["appSecret"]["format"] = json!("password");
    models.insert("oAuth2Facebook".into(), model);

    let mut model = provider("OAuth2Tradeshift", json!(["tradeshift", "tradeshiftBox"]));
    model.required(
        "oauth2ClientId",
        "string",
        "Tradeshift OAuth2 client ID.",
        "",
        "appwrite-test-org.appwrite-test-app",
    );
    model.required(
        "oauth2ClientSecret",
        "string",
        "Tradeshift OAuth2 client secret.",
        "",
        "7cb52700-0000-0000-0000-000000ca5b83",
    );
    model.rules["oauth2ClientSecret"]["format"] = json!("password");
    models.insert("oAuth2Tradeshift".into(), model);

    let mut model = provider("OAuth2Paypal", json!(["paypal", "paypalSandbox"]));
    client_id(
        &mut model,
        "PayPal OAuth2 client ID.",
        "AdhIEG7-000000000000-0000000000000000000000000000000-0000000000000000000000-2pyB",
    );
    model.required(
        "secretKey",
        "string",
        "PayPal OAuth2 secret key.",
        "",
        "EH8KCXtew--000000000000000000000000000000000000000_C-1_5UP_000000000000000CB7KDp",
    );
    model.rules["secretKey"]["format"] = json!("password");
    models.insert("oAuth2Paypal".into(), model);

    let mut model = provider("OAuth2Gitlab", json!("gitlab"));
    model.required(
        "applicationId",
        "string",
        "GitLab OAuth2 application ID.",
        "",
        "d41ffe0000000000000000000000000000000000000000000000000000d5e252",
    );
    model.required(
        "secret",
        "string",
        "GitLab OAuth2 secret.",
        "",
        "gloas-838cfa0000000000000000000000000000000000000000000000000000ecbb38",
    );
    model.rules["secret"]["format"] = json!("password");
    model.required(
        "endpoint",
        "string",
        "GitLab OAuth2 endpoint URL. Defaults to https://gitlab.com for self-hosted instances.",
        "",
        "https://gitlab.com",
    );
    models.insert("oAuth2Gitlab".into(), model);

    let mut model = provider("OAuth2Appwrite", json!("appwrite"));
    client_id(&mut model, "Appwrite OAuth2 client ID.", "6a42000000000000b5a0");
    client_secret(
        &mut model,
        "Appwrite OAuth2 client secret.",
        "b86afd000000000000000000000000000000000000000000000000000ced5f93",
    );
    models.insert("oAuth2Appwrite".into(), model);

    let mut model = provider("OAuth2Authentik", json!("authentik"));
    client_id(&mut model, "Authentik OAuth2 client ID.", "dTKOPa0000000000000000000000000000e7G8hv");
    client_secret(
        &mut model,
        "Authentik OAuth2 client secret.",
        "ntQadq000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000Hp5WK",
    );
    model.required("endpoint", "string", "Authentik OAuth2 endpoint domain.", "", "example.authentik.com");
    models.insert("oAuth2Authentik".into(), model);

    let mut model = provider("OAuth2Auth0", json!("auth0"));
    client_id(&mut model, "Auth0 OAuth2 client ID.", "OaOkIA000000000000000000005KLSYq");
    client_secret(
        &mut model,
        "Auth0 OAuth2 client secret.",
        "zXz0000-00000000000000000000000000000-00000000000000000000PJafnF",
    );
    prompt(&mut model, "Auth0 OAuth2 prompt values.", json!(["none", "login", "consent"]), json!([]), json!(["none"]));
    model.required("endpoint", "string", "Auth0 OAuth2 endpoint domain.", "", "example.us.auth0.com");
    models.insert("oAuth2Auth0".into(), model);

    let mut model = provider("OAuth2FusionAuth", json!("fusionauth"));
    client_id(&mut model, "FusionAuth OAuth2 client ID.", "b2222c00-0000-0000-0000-000000862097");
    client_secret(&mut model, "FusionAuth OAuth2 client secret.", "Jx4s0C0000000000000000000000000000000wGqLsc");
    model.required("endpoint", "string", "FusionAuth OAuth2 endpoint domain.", "", "example.fusionauth.io");
    models.insert("oAuth2FusionAuth".into(), model);

    let mut model = provider("OAuth2Keycloak", json!("keycloak"));
    client_id(&mut model, "Keycloak OAuth2 client ID.", "appwrite-o0000000st-app");
    client_secret(&mut model, "Keycloak OAuth2 client secret.", "jdjrJd00000000000000000000HUsaZO");
    model.required("endpoint", "string", "Keycloak OAuth2 endpoint domain.", "", "keycloak.example.com");
    model.required("realmName", "string", "Keycloak OAuth2 realm name.", "", "appwrite-realm");
    models.insert("oAuth2Keycloak".into(), model);

    let mut model = provider("OAuth2Oidc", json!("oidc"));
    client_id(&mut model, "OpenID Connect OAuth2 client ID.", "qibI2x0000000000000000000000000006L2YFoG");
    client_secret(
        &mut model,
        "OpenID Connect OAuth2 client secret.",
        "Ah68ed000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000003qpcHV",
    );
    prompt(
        &mut model,
        "OpenID Connect prompt values controlling the authentication and consent screens.",
        json!(["none", "login", "consent", "select_account"]),
        json!([]),
        json!(["none"]),
    );
    model.required("wellKnownURL", "string", "OpenID Connect well-known configuration URL. When set, authorization, token, and user info endpoints can be discovered automatically.", "", "https://myoauth.com/.well-known/openid-configuration");
    model.required(
        "authorizationURL",
        "string",
        "OpenID Connect authorization endpoint URL.",
        "",
        "https://myoauth.com/oauth2/authorize",
    );
    model.required("tokenURL", "string", "OpenID Connect token endpoint URL.", "", "https://myoauth.com/oauth2/token");
    model.required(
        "userInfoURL",
        "string",
        "OpenID Connect user info endpoint URL.",
        "",
        "https://myoauth.com/oauth2/userinfo",
    );
    model.optional(
        "maxAge",
        "integer",
        "Maximum authentication age in seconds. When set, the user must have authenticated within this many seconds.",
        Value::Null,
        3600,
    );
    models.insert("oAuth2Oidc".into(), model);

    let mut model = provider("OAuth2Okta", json!("okta"));
    client_id(&mut model, "Okta OAuth2 client ID.", "0oa00000000000000698");
    client_secret(
        &mut model,
        "Okta OAuth2 client secret.",
        "Kiq0000000000000000000000000000000000000-00000000000H2L5-3SJ-vRV",
    );
    prompt(&mut model, "Okta OAuth2 prompt values.", json!(["none", "login", "consent"]), json!([]), json!(["none"]));
    model.required("domain", "string", "Okta OAuth2 domain.", "", "trial-6400025.okta.com");
    model.required(
        "authorizationServerId",
        "string",
        "Okta OAuth2 authorization server ID.",
        "",
        "aus000000000000000h7z",
    );
    models.insert("oAuth2Okta".into(), model);

    let mut model = provider("OAuth2Kick", json!("kick"));
    client_id(&mut model, "Kick OAuth2 client ID.", "01KQ7C00000000000001MFHS32");
    client_secret(
        &mut model,
        "Kick OAuth2 client secret.",
        "34ac5600000000000000000000000000000000000000000000000000e830c8b",
    );
    models.insert("oAuth2Kick".into(), model);

    let mut model = provider("OAuth2Vipps", json!(["vipps", "vippsSandbox"]));
    client_id(&mut model, "Vipps MobilePay OAuth2 client ID.", "9a3a4b3e-0000-0000-0000-0f1a6d1c3b2e");
    client_secret(&mut model, "Vipps MobilePay OAuth2 client secret.", "Ay1jb000000000000000000000000000000Vx3k");
    models.insert("oAuth2Vipps".into(), model);

    let mut model = provider("OAuth2Apple", json!("apple"));
    model.required("serviceId", "string", "Apple OAuth2 service ID.", "", "ip.appwrite.app.web");
    model.required("keyId", "string", "Apple OAuth2 key ID.", "", "P4000000N8");
    model.required("teamId", "string", "Apple OAuth2 team ID.", "", "D4000000R6");
    model.required(
        "p8File",
        "string",
        "Apple OAuth2 .p8 private key file contents. The secret key wrapped by the PEM markers is 200 characters long.",
        "",
        "-----BEGIN PRIVATE KEY-----MIGTAg...jy2Xbna-----END PRIVATE KEY-----",
    );
    model.rules["p8File"]["format"] = json!("password");
    model.required("nativeEnabled", "boolean", "Native Sign in with Apple is active and can be used to create sessions from an ID token. Independent of enabled, which only controls the browser-based flow.", false, false);
    model.required(
        "nativeClientIds",
        "string",
        "App bundle IDs accepted as ID token audiences for native Sign in with Apple, next to the Services ID.",
        json!([]),
        json!(["com.example.app"]),
    );
    model.rules["nativeClientIds"]["array"] = json!(true);
    models.insert("oAuth2Apple".into(), model);

    let mut model = provider("OAuth2Microsoft", json!("microsoft"));
    model.required(
        "applicationId",
        "string",
        "Microsoft OAuth2 application ID.",
        "",
        "00001111-aaaa-2222-bbbb-3333cccc4444",
    );
    model.required(
        "applicationSecret",
        "string",
        "Microsoft OAuth2 application secret.",
        "",
        "A1bC2dE3fH4iJ5kL6mN7oP8qR9sT0u",
    );
    model.rules["applicationSecret"]["format"] = json!("password");
    prompt(
        &mut model,
        "Microsoft OAuth2 prompt values.",
        json!(["none", "login", "consent", "select_account"]),
        json!([]),
        json!(["none"]),
    );
    model.required(
        "tenant",
        "string",
        "Microsoft Entra ID tenant identifier. Use 'common', 'organizations', 'consumers' or a specific tenant ID.",
        "",
        "common",
    );
    models.insert("oAuth2Microsoft".into(), model);

    let mut model = provider("OAuth2Resend", json!("resend"));
    client_id(&mut model, "Resend OAuth2 client ID.", "f47ac10b-58cc-4372-a567-0e02b2c3d479");
    client_secret(
        &mut model,
        "Resend OAuth2 client secret.",
        "9c1e4b00000000000000000000000000000000000000000000000000a72d5f4",
    );
    models.insert("oAuth2Resend".into(), model);

    let mut model = provider("OAuth2Bird", json!("bird"));
    client_id(&mut model, "Bird OAuth2 client ID.", "oac_01m7sv000000000000008r9qt6");
    client_secret(&mut model, "Bird OAuth2 client secret.", "D6XGgt0000000000000000000000000000000l7JvQ8");
    models.insert("oAuth2Bird".into(), model);

    let mut model = provider("OAuth2TikTok", json!("tiktok"));
    client_id(&mut model, "TikTok OAuth2 client key.", "awz000000000tyw0");
    client_secret(&mut model, "TikTok OAuth2 client secret.", "6wXewM00000000000000000000yXnite");
    models.insert("oAuth2TikTok".into(), model);

    let mut model = provider("OAuth2Kakao", json!("kakao"));
    client_id(&mut model, "Kakao OAuth2 REST API key.", "839ff5000000000000000000013206de");
    client_secret(&mut model, "Kakao OAuth2 client secret.", "jLNVOK00000000000000000000yJebea");
    prompt(
        &mut model,
        "Kakao OAuth2 prompt values.",
        json!(["none", "login", "create", "select_account"]),
        json!([]),
        json!(["none"]),
    );
    models.insert("oAuth2Kakao".into(), model);

    let mut model = provider("OAuth2Naver", json!("naver"));
    client_id(&mut model, "Naver OAuth2 client ID.", "jK8pQ0000000000000Zv");
    client_secret(&mut model, "Naver OAuth2 client secret.", "9f42A0000000000c1dEb");
    models.insert("oAuth2Naver".into(), model);

    models.insert("oAuth2ProviderList".into(), provider_list());
}
