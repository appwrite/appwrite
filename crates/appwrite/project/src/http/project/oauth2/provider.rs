use appwrite_core::response::Render;
use appwrite_core::unported::Reason;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;
use utopia_database::Document;

#[derive(Clone, Copy)]
pub(super) struct MissingCatalog;

impl Reason for MissingCatalog {
    fn name(self) -> &'static str {
        "project-oauth2-catalog-unavailable"
    }

    fn message(self) -> &'static str {
        "The OAuth2 provider catalog is unavailable."
    }
}

pub(super) fn catalog() -> Option<&'static Map<String, Value>> {
    static CATALOG: LazyLock<Option<Map<String, Value>>> = LazyLock::new(|| {
        let path = appwrite_core::config::assets_root().join("app/config/oAuthProviders.json");
        let bytes = std::fs::read(path).ok()?;
        serde_json::from_slice::<Map<String, Value>>(&bytes).ok().filter(|entries| !entries.is_empty())
    });
    CATALOG.as_ref()
}

pub(super) fn available(id: &str, config: &Value) -> bool {
    config["enabled"] == true
        && super::super::ROUTES.iter().any(|route| {
            route.method().as_str() == "PATCH" && route.path().strip_prefix("/v1/project/oauth2/") == Some(id)
        })
}

#[derive(Serialize)]
pub(super) struct Provider<'a> {
    #[serde(rename = "$id")]
    id: &'a str,
    enabled: bool,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

impl<'a> Provider<'a> {
    pub fn projection(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([("$id", self.id.into()), ("enabled", self.enabled.into())])
    }

    pub fn new(id: &'a str, stored: &Value, render: Render) -> Self {
        let (client, secret) = match id {
            "apple" => ("serviceId", "p8File"),
            "bitbucket" => ("key", "secret"),
            "dailymotion" => ("apiKey", "apiSecret"),
            "disqus" => ("publicKey", "secretKey"),
            "dropbox" => ("appKey", "appSecret"),
            "etsy" => ("keyString", "sharedSecret"),
            "facebook" => ("appId", "appSecret"),
            "gitlab" => ("applicationId", "secret"),
            "linkedin" => ("clientId", "primaryClientSecret"),
            "microsoft" => ("applicationId", "applicationSecret"),
            "notion" => ("oauthClientId", "oauthClientSecret"),
            "paypal" | "paypalSandbox" => ("clientId", "secretKey"),
            "salesforce" => ("customerKey", "customerSecret"),
            "stripe" => ("clientId", "apiSecretKey"),
            "tradeshift" | "tradeshiftBox" => ("oauth2ClientId", "oauth2ClientSecret"),
            "x" => ("customerKey", "secretKey"),
            _ => ("clientId", "clientSecret"),
        };
        let enabled = stored[format!("{id}Enabled")] == true;
        let mut fields = Map::new();
        fields.insert(client.into(), json!(stored[format!("{id}Appid")].as_str().unwrap_or_default()));
        let decoded = stored[format!("{id}Secret")]
            .as_str()
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            .unwrap_or_default();
        let mut text = |name: &str, key: &str| {
            fields.insert(name.into(), json!(decoded[key].as_str().unwrap_or_default()));
        };
        if id == "apple" {
            text("keyId", "keyID");
            text("teamId", "teamID");
        }
        fields.insert(secret.into(), json!(""));
        if matches!(
            id,
            "auth0" | "discord" | "github" | "google" | "kakao" | "microsoft" | "oidc" | "okta" | "salesforce" | "zoho"
        ) {
            let prompt = decoded["prompt"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| if id == "google" { vec![json!("consent")] } else { vec![] });
            fields.insert("prompt".into(), Value::Array(prompt));
        }
        let extra: &[(&str, &str)] = match id {
            "auth0" => &[("endpoint", "auth0Domain")],
            "authentik" => &[("endpoint", "authentikDomain")],
            "clerk" => &[("endpoint", "clerkDomain")],
            "fusionauth" => &[("endpoint", "fusionAuthDomain")],
            "gitlab" => &[("endpoint", "endpoint")],
            "keycloak" => &[("endpoint", "keycloakDomain"), ("realmName", "keycloakRealm")],
            "microsoft" => &[("tenant", "tenantID")],
            "oidc" => &[
                ("wellKnownURL", "wellKnownEndpoint"),
                ("authorizationURL", "authorizationEndpoint"),
                ("tokenURL", "tokenEndpoint"),
                ("userInfoURL", "userInfoEndpoint"),
            ],
            "okta" => &[("domain", "oktaDomain"), ("authorizationServerId", "authorizationServerId")],
            _ => &[],
        };
        for &(name, key) in extra {
            fields.insert(name.into(), json!(decoded[key].as_str().unwrap_or_default()));
        }
        if id == "oidc" {
            fields.insert("maxAge".into(), json!(decoded["maxAge"].as_i64()));
        }
        if matches!(id, "apple" | "google") {
            fields.insert("nativeEnabled".into(), json!(stored[format!("{id}NativeEnabled")] == true));
            fields.insert(
                "nativeClientIds".into(),
                Value::Array(stored[format!("{id}ClientIds")].as_array().cloned().unwrap_or_default()),
            );
        }
        if id == "oidc" && render.before(1, 9, 4) {
            for (name, older) in [("tokenURL", "tokenUrl"), ("userInfoURL", "userInfoUrl")] {
                if let Some(value) = fields.shift_remove(name) {
                    fields.insert(older.into(), value);
                }
            }
        }
        Self { id, enabled, fields }
    }
}
