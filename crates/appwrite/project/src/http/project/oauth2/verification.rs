use super::update::{decode, truthy};
use php_std::encoding::urlencode;
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use utopia_client::Client;

const CODE: &str = "intentionally-invalid-code";
const REDIRECT: &str = "https://invalid.appwrite.callback/intentionally-invalid";
const SHORT_REDIRECT: &str = "intentionally-invalid-redirect";
const VERIFIER: &str = "intentionally-invalid-verifier-intentionally-invalid";
const MAX_BODY: usize = 20 * 1000 * 1000;

pub(super) enum Requirement {
    None,
    Fields(&'static [(&'static str, &'static str)]),
    Probe(Probe),
}

pub(super) enum Probe {
    Form {
        endpoint: &'static str,
        accept_json: bool,
        utf8: bool,
        verifier: bool,
        structured_secret: bool,
        invalid: &'static str,
    },
    Github,
    HuggingFace,
}

impl Requirement {
    pub fn for_provider(provider: &str) -> Self {
        match provider {
            "authentik" => Self::Fields(&[("authentikDomain", "Authentik endpoint is required.")]),
            "clerk" => Self::Fields(&[("clerkDomain", "Clerk endpoint is required.")]),
            "fusionauth" => Self::Fields(&[("fusionAuthDomain", "FusionAuth endpoint is required.")]),
            "keycloak" => Self::Fields(&[
                ("keycloakDomain", "Keycloak endpoint is required."),
                ("keycloakRealm", "Keycloak realm name is required."),
            ]),
            "github" => Self::Probe(Probe::Github),
            "huggingface" => Self::Probe(Probe::HuggingFace),
            "bird" => Self::Probe(Probe::Form {
                endpoint: "https://platform.bird.com/v1/oauth/token",
                accept_json: false,
                utf8: false,
                verifier: true,
                structured_secret: false,
                invalid: "Bird application with the provided Client ID and/or Client Secret is invalid.",
            }),
            "cloudflare" => Self::Probe(Probe::Form {
                endpoint: "https://dash.cloudflare.com/oauth2/token",
                accept_json: true,
                utf8: false,
                verifier: true,
                structured_secret: false,
                invalid: "Cloudflare application with the provided Client ID and/or Client Secret is invalid.",
            }),
            "kakao" => Self::Probe(Probe::Form {
                endpoint: "https://kauth.kakao.com/oauth/token",
                accept_json: false,
                utf8: true,
                verifier: false,
                structured_secret: true,
                invalid: "Kakao application with the provided REST API key and/or Client Secret is invalid.",
            }),
            "resend" => Self::Probe(Probe::Form {
                endpoint: "https://api.resend.com/oauth/token",
                accept_json: false,
                utf8: false,
                verifier: true,
                structured_secret: false,
                invalid: "Resend application with the provided Client ID and/or Client Secret is invalid.",
            }),
            "webflow" => Self::Probe(Probe::Form {
                endpoint: "https://api.webflow.com/oauth/access_token",
                accept_json: false,
                utf8: false,
                verifier: false,
                structured_secret: false,
                invalid: "Webflow application with the provided Client ID and/or Client Secret is invalid.",
            }),
            _ => Self::None,
        }
    }
}

pub(super) async fn verify(requirement: Requirement, id: &str, stored_secret: &str) -> Result<(), String> {
    match requirement {
        Requirement::None => Ok(()),
        Requirement::Fields(fields) => {
            let decoded = decode(stored_secret);
            if let Some((_, error)) = fields.iter().find(|(key, _)| !truthy(&decoded, key)) {
                return Err((*error).into());
            }
            Ok(())
        }
        Requirement::Probe(probe) => probe.verify(id, stored_secret).await,
    }
}

impl Probe {
    async fn verify(self, id: &str, stored_secret: &str) -> Result<(), String> {
        let client = client()?;
        let decoded = decode(stored_secret);
        let secret = decoded.get("clientSecret").and_then(Value::as_str).unwrap_or(stored_secret);
        let form_type = "application/x-www-form-urlencoded";
        let request = match &self {
            Self::Github => {
                client.post("https://github.com/login/oauth/access_token").header("accept", "application/json").query(
                    &[("client_id", id), ("client_secret", secret), ("code", CODE), ("redirect_uri", SHORT_REDIRECT)],
                )
            }
            Self::HuggingFace => client
                .post("https://huggingface.co/oauth/token")
                .basic_auth(id, stored_secret)
                .header("content-type", form_type)
                .body(form(&[
                    ("grant_type", "authorization_code"),
                    ("code", CODE),
                    ("redirect_uri", SHORT_REDIRECT),
                    ("client_id", id),
                ])),
            Self::Form { endpoint, accept_json, utf8, verifier, structured_secret, .. } => {
                let secret = if *structured_secret { secret } else { stored_secret };
                let mut fields = vec![
                    ("grant_type", "authorization_code"),
                    ("client_id", id),
                    ("client_secret", secret),
                    ("code", CODE),
                    ("redirect_uri", REDIRECT),
                ];
                if *verifier {
                    fields.push(("code_verifier", VERIFIER));
                }
                let content_type = if *utf8 { "application/x-www-form-urlencoded;charset=utf-8" } else { form_type };
                let request = client.post(*endpoint).header("content-type", content_type).body(form(&fields));
                if *accept_json { request.header("accept", "application/json") } else { request }
            }
        };

        let mut bytes = Vec::new();
        request
            .timeout(Duration::from_secs(15))
            .stream(|chunk| {
                if bytes.len().saturating_add(chunk.len()) > MAX_BODY {
                    return Err(std::io::Error::other("OAuth2 provider response is too large.").into());
                }
                bytes.extend_from_slice(&chunk);
                Ok(())
            })
            .await
            .map_err(|_| "OAuth2 provider request failed.".to_owned())?;
        let body = serde_json::from_slice::<Value>(&bytes).unwrap_or_default();
        let error = match (self, body["error"].as_str()) {
            (Self::Github, Some("Not Found")) => Some("GitHub application with provided Client ID is does not exist."),
            (Self::Github, Some("incorrect_client_credentials")) => Some(
                "GitHub application with provided Client ID is valid, but the provided Client Secret is incorrect.",
            ),
            (Self::HuggingFace, Some("invalid_client")) => {
                Some("Hugging Face application with the provided Client ID and/or Client Secret is invalid.")
            }
            (Self::Form { invalid, .. }, Some("invalid_client")) => Some(invalid),
            _ => None,
        };
        error.map_or(Ok(()), |error| Err(error.into()))
    }
}

fn client() -> Result<Client, String> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            let destinations = appwrite_core::network::public_internet().map_err(|error| error.to_string())?;
            Ok(Client::new()
                .with_destinations(Arc::new(destinations))
                .with_follow_redirects(true)
                .with_max_redirects(5)
                .with_trace_propagation(false))
        })
        .clone()
}

fn form(fields: &[(&str, &str)]) -> String {
    fields.iter().map(|(key, value)| format!("{key}={}", urlencode(value.as_bytes()))).collect::<Vec<_>>().join("&")
}
