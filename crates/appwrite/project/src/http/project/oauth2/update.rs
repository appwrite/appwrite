use super::provider::{MissingCatalog, Provider, catalog};
use super::verification::{self, Requirement};
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result};
use php_std::value as php;
use serde_json::{Map, Value as Json};
use utopia_database::value::{Array, as_str};
use utopia_database::{Document, Value};

const PROVIDERS: &str = "oAuthProviders";
const PROJECTS: &str = "projects";
const UPDATE_ATTEMPTS: usize = 3;
const CREDENTIAL_SUFFIXES: [&str; 5] = ["Appid", "Secret", "Enabled", "ClientIds", "NativeEnabled"];

#[derive(Default)]
pub(super) struct Update {
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub enabled: Option<bool>,
    pub prompt: Option<Vec<String>>,
    pub native_client_ids: Option<Vec<String>>,
    pub native_enabled: Option<bool>,
    pub other: Extras,
}

#[derive(Default)]
pub(super) struct Extras {
    pub endpoint: Option<String>,
    pub realm_name: Option<String>,
    pub tenant: Option<String>,
    pub domain: Option<String>,
    pub authorization_server_id: Option<String>,
    pub authorization_url: Option<String>,
    pub well_known_url: Option<String>,
    pub token_url: Option<String>,
    pub user_info_url: Option<String>,
    pub max_age: Option<i64>,
    pub key_id: Option<String>,
    pub team_id: Option<String>,
}

#[derive(Clone, Copy)]
enum Format {
    Plain,
    Prompt,
    Apple,
    Google,
    Endpoint(&'static str),
    Auth0,
    Keycloak,
    Microsoft,
    Oidc,
    Okta,
}

impl Format {
    fn for_provider(provider: &str) -> Self {
        match provider {
            "apple" => Self::Apple,
            "auth0" => Self::Auth0,
            "authentik" => Self::Endpoint("authentikDomain"),
            "clerk" => Self::Endpoint("clerkDomain"),
            "fusionauth" => Self::Endpoint("fusionAuthDomain"),
            "gitlab" => Self::Endpoint("endpoint"),
            "google" => Self::Google,
            "keycloak" => Self::Keycloak,
            "microsoft" => Self::Microsoft,
            "oidc" => Self::Oidc,
            "okta" => Self::Okta,
            "discord" | "github" | "kakao" | "salesforce" | "zoho" => Self::Prompt,
            _ => Self::Plain,
        }
    }

    fn always_encode(self) -> bool {
        matches!(
            self,
            Self::Google
                | Self::Keycloak
                | Self::Microsoft
                | Self::Oidc
                | Self::Endpoint("authentikDomain" | "fusionAuthDomain")
        )
    }

    fn endpoint_changes<'a>(self, extra: &'a Extras) -> Vec<(&'static str, Option<&'a str>)> {
        match self {
            Self::Endpoint(member) => vec![(member, extra.endpoint.as_deref())],
            Self::Auth0 => vec![("auth0Domain", extra.endpoint.as_deref())],
            Self::Keycloak => {
                vec![("keycloakDomain", extra.endpoint.as_deref()), ("keycloakRealm", extra.realm_name.as_deref())]
            }
            Self::Oidc => vec![
                ("wellKnownEndpoint", extra.well_known_url.as_deref()),
                ("authorizationEndpoint", extra.authorization_url.as_deref()),
                ("tokenEndpoint", extra.token_url.as_deref()),
                ("userInfoEndpoint", extra.user_info_url.as_deref()),
            ],
            Self::Okta => vec![
                ("oktaDomain", extra.domain.as_deref()),
                ("authorizationServerId", extra.authorization_server_id.as_deref()),
            ],
            _ => Vec::new(),
        }
    }

    fn has_prompt(self) -> bool {
        matches!(self, Self::Prompt | Self::Google | Self::Auth0 | Self::Microsoft | Self::Oidc | Self::Okta)
    }
}

#[derive(Clone, Copy)]
struct ProviderVerification;

impl Reason for ProviderVerification {
    fn name(self) -> &'static str {
        "project-oauth2-provider-verification"
    }

    fn message(self) -> &'static str {
        "OAuth2 provider credentials cannot be verified in a dry run."
    }
}

pub(super) async fn action(ctx: &mut ActionContext<'_>, provider: &'static str, params: Update) -> Result<Reply> {
    let catalog = catalog().ok_or_else(|| ctx.refuse(MissingCatalog))?;
    if !catalog.contains_key(provider) {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("Provider {provider} is not supported by server configuration."),
        ));
    }
    if matches!(Requirement::for_provider(provider), Requirement::Probe(_))
        && (ctx.is_shadow() || appwrite_core::shadow::dry_run().is_some())
        && (params.enabled == Some(true)
            || (params.enabled.is_none() && params.native_enabled.is_none() && params.native_client_ids.is_none()))
    {
        return Err(ctx.refuse(ProviderVerification));
    }

    let db = ctx.platform_db()?;
    let id = ctx.project().id.clone();
    let render = ctx.render();
    let keys = CREDENTIAL_SUFFIXES.map(|suffix| format!("{provider}{suffix}"));

    let mut snapshot = snapshot(&settings(&ctx.project().document)?, &keys);
    for _ in 0..UPDATE_ATTEMPTS {
        let prepared = params.prepare(provider, &snapshot).await;
        let result = ctx
            .change_project(|row| {
                let mut merged = settings(row)?;
                if self::snapshot(&merged, &keys) != snapshot {
                    return Err(Error::new(ErrorType::TransactionConflict));
                }

                for (key, value) in keys.iter().zip(prepared.as_ref().map_err(Clone::clone)?) {
                    if let Some(value) = value {
                        merged.set(key.as_str().into(), value.clone());
                    }
                }

                let stored = Value::Array(merged);
                let answer = Provider::new(provider, &stored.to_json(), render);
                let mut changes = Document::default();
                changes.put(PROVIDERS, stored);
                Ok((changes, answer))
            })
            .await;

        match result {
            Ok((_, answer)) => {
                ctx.event_param("providerId", provider);
                return Ok(ctx.ok(&answer));
            }
            Err(error) if error.kind == ErrorType::TransactionConflict => {
                let row = db
                    .authorization()
                    .skip(db.with_transaction(|| async { db.get_document(PROJECTS, &id, Vec::new(), true).await }))
                    .await?;
                if row.is_empty() {
                    return Err(Error::new(ErrorType::ProjectNotFound));
                }
                snapshot = self::snapshot(&settings(&row)?, &keys);
            }
            Err(error) => return Err(error),
        }
    }
    Err(Error::new(ErrorType::TransactionConflict))
}

type Snapshot = [Option<Value>; CREDENTIAL_SUFFIXES.len()];

fn settings(row: &Document) -> Result<Array> {
    match row.get(PROVIDERS) {
        None | Some(Value::Null) => Ok(Array::default()),
        Some(Value::Array(entries) | Value::Object(entries)) => Ok(entries.clone()),
        _ => Err(Error::new(ErrorType::GeneralServerError)),
    }
}

fn snapshot(settings: &Array, keys: &[String; CREDENTIAL_SUFFIXES.len()]) -> Snapshot {
    std::array::from_fn(|i| settings.get_str(&keys[i]).cloned())
}

impl Update {
    async fn prepare(&self, provider: &str, previous: &Snapshot) -> Result<Snapshot> {
        let [mut app, mut secret, mut enabled, mut native_ids, mut native_enabled] = previous.clone();
        let format = Format::for_provider(provider);
        let raw = secret.as_ref().and_then(as_str).unwrap_or_default();

        if let Some(value) = &self.client_id {
            app = Some(value.as_str().into());
        }
        if let Some(value) = self.encoded_secret(format, provider, raw)? {
            secret = Some(value.as_str().into());
        }
        if let Some(value) = self.enabled {
            enabled = Some(value.into());
        }
        if let Some(value) = &self.native_client_ids {
            native_ids = Some(utopia_database::value::list(value.iter().map(|value| Value::from(value.as_str()))));
        }
        if let Some(value) = self.native_enabled {
            native_enabled = Some(value.into());
        }

        let app_id = app.as_ref().and_then(as_str).unwrap_or_default();
        let stored_secret = secret.as_ref().and_then(as_str).unwrap_or_default();
        if self.native_enabled == Some(true)
            && !present(app_id)
            && !native_ids
                .as_ref()
                .is_some_and(|ids| ids.to_json().as_array().is_some_and(|ids| ids.iter().any(php::truthy)))
        {
            return Err(invalid(
                "A client ID or at least one native client ID is required when enabling native sign-in, so tokens can be matched to your app.",
            ));
        }

        let implicit = self.enabled.is_none() && self.native_enabled.is_none() && self.native_client_ids.is_none();
        if self.enabled == Some(true) || implicit {
            let verified = if present(app_id) && has_secret(stored_secret) {
                verification::verify(Requirement::for_provider(provider), app_id, stored_secret).await
            } else {
                Err("Client ID and Client Secret are required when enabling OAuth2 provider.".into())
            };
            match verified {
                Ok(()) => enabled = Some(true.into()),
                Err(error) if self.enabled == Some(true) => {
                    return Err(invalid(format!("Could not enable OAuth2 provider: {error}")));
                }
                Err(_) => {}
            }
        }
        Ok([app, secret, enabled, native_ids, native_enabled])
    }

    fn encoded_secret(&self, format: Format, provider: &str, raw: &str) -> Result<Option<String>> {
        if matches!(format, Format::Plain) {
            return Ok(self.client_secret.clone());
        }
        if let Some(prompt) = &self.prompt {
            if matches!(format, Format::Google) && prompt.is_empty() {
                return Err(invalid("Prompt array cannot be empty."));
            }
            if prompt.len() > 1 && prompt.iter().any(|value| value == "none") {
                return Err(invalid(
                    "When \"none\" is used as a prompt value, it must be the only element in the array.",
                ));
            }
        }

        let mut existing = decode(raw);
        if matches!(format, Format::Prompt | Format::Google) && existing.is_empty() && present(raw) {
            existing.insert("clientSecret".into(), raw.into());
        }
        if matches!(format, Format::Apple) {
            if self.client_secret.is_none() && self.other.key_id.is_none() && self.other.team_id.is_none() {
                return Ok(None);
            }
            let mut encoded = Map::new();
            for (key, value) in [
                ("p8", self.client_secret.as_deref()),
                ("keyID", self.other.key_id.as_deref()),
                ("teamID", self.other.team_id.as_deref()),
            ] {
                encoded.insert(key.into(), replacement(&existing, key, value, "".into()));
            }
            return Ok(Some(Json::Object(encoded).to_string()));
        }

        let endpoints = format.endpoint_changes(&self.other);
        if self.client_secret.is_none()
            && existing.get("clientSecret").is_some_and(php::truthy)
            && endpoints.iter().any(|(key, value)| {
                value.is_some_and(|value| existing.get(*key).and_then(Json::as_str).unwrap_or_default() != value)
            })
        {
            let secret = if provider == "gitlab" { "secret" } else { "clientSecret" };
            return Err(invalid(format!("Param \"{secret}\" is required when changing the provider endpoint.")));
        }

        let mut encoded = Map::new();
        encoded.insert(
            "clientSecret".into(),
            replacement(&existing, "clientSecret", self.client_secret.as_deref(), "".into()),
        );
        for (key, value) in &endpoints {
            encoded.insert((*key).into(), replacement(&existing, key, *value, "".into()));
        }
        if matches!(format, Format::Microsoft) {
            encoded
                .insert("tenantID".into(), replacement(&existing, "tenantID", self.other.tenant.as_deref(), "".into()));
        }
        if format.has_prompt() {
            let default =
                if matches!(format, Format::Google) { serde_json::json!(["consent"]) } else { serde_json::json!([]) };
            let prompt = self
                .prompt
                .as_ref()
                .map(|prompt| serde_json::json!(prompt))
                .or_else(|| existing.get("prompt").filter(|value| !value.is_null()).cloned())
                .unwrap_or(default);
            encoded.insert("prompt".into(), prompt);
        }
        if matches!(format, Format::Oidc) {
            encoded.insert(
                "maxAge".into(),
                self.other.max_age.map(Json::from).or_else(|| existing.get("maxAge").cloned()).unwrap_or(Json::Null),
            );
        }
        if self.enabled == Some(true) {
            if matches!(format, Format::Oidc)
                && !truthy(&encoded, "wellKnownEndpoint")
                && !["authorizationEndpoint", "tokenEndpoint", "userInfoEndpoint"]
                    .iter()
                    .all(|key| truthy(&encoded, key))
            {
                return Err(invalid(
                    "Enabling OpenID Connect requires either wellKnownURL, or all of authorizationURL, tokenURL, and userInfoURL.",
                ));
            }
            if matches!(format, Format::Okta) && !truthy(&encoded, "oktaDomain") {
                return Err(invalid("Domain is required when enabling Okta OAuth2 provider."));
            }
        }
        let changed =
            self.client_secret.is_some() || self.prompt.is_some() || endpoints.iter().any(|(_, value)| value.is_some());
        Ok((format.always_encode() || changed).then(|| Json::Object(encoded).to_string()))
    }
}

fn replacement(existing: &Map<String, Json>, key: &str, value: Option<&str>, default: Json) -> Json {
    value.map(Json::from).or_else(|| existing.get(key).filter(|value| !value.is_null()).cloned()).unwrap_or(default)
}

pub(super) fn decode(raw: &str) -> Map<String, Json> {
    serde_json::from_str::<Map<String, Json>>(raw).unwrap_or_default()
}

pub(super) fn truthy(values: &Map<String, Json>, name: &str) -> bool {
    values.get(name).is_some_and(php::truthy)
}

fn present(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

fn has_secret(raw: &str) -> bool {
    decode(raw).get("clientSecret").map_or_else(|| present(raw), php::truthy)
}

fn invalid(message: impl Into<std::borrow::Cow<'static, str>>) -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, message)
}
