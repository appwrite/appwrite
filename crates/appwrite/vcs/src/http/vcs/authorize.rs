use super::Authorize;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context, Reply};
use appwrite_core::{Error, ErrorType, Result};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use php_std::encoding::urlencode;
use php_std::json::{self, Flags};
use serde_json::{Value, json};
use sha2::Sha256;
use utopia_database::datetime::Timestamp;
use utopia_http::{Response, StatusCode};
use utopia_system::env_or;

pub(super) struct Redirect;
impl Parameter for Redirect {
    fn metadata(&self) -> Value {
        json!({"validator":"Redirect","default":"","optional":true,"injections":["redirectValidator"]})
    }
}
impl Input for Redirect {
    type Output = String;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<String> {
        let Some(value) = ctx.param(name).filter(|v| !v.is_null()) else { return Ok(String::new()) };
        let url = value.as_str().ok_or_else(|| Error::invalid_param(name, "Invalid URI."))?;
        ctx.validate_redirect(url).map_err(|why| Error::invalid_param(name, &why))?;
        Ok(url.to_owned())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Provider {
    Github,
    Origin,
    Entire,
    Gitea,
    Gitlab,
    Bitbucket,
}

impl Provider {
    fn key(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Origin => "origin",
            Self::Entire => "entire",
            Self::Gitea => "gitea",
            Self::Gitlab => "gitlab",
            Self::Bitbucket => "bitbucket",
        }
    }

    fn configured(self) -> Result<()> {
        let variables: &[&str] = match self {
            Self::Github => return Ok(()),
            Self::Origin => &["CLIENT_ID", "PRIVATE_KEY"],
            Self::Entire => &["PLUGIN", "PRIVATE_KEY", "ISSUER"],
            Self::Gitea => &["ENDPOINT", "CLIENT_ID", "CLIENT_SECRET", "WEBHOOK_SECRET"],
            Self::Gitlab | Self::Bitbucket => &["CLIENT_ID", "CLIENT_SECRET", "WEBHOOK_SECRET"],
        };
        let prefix = format!("_APP_VCS_{}_", self.key().to_uppercase());
        if variables.iter().all(|suffix| !matches!(env_or(&format!("{prefix}{suffix}"), "").as_ref(), "" | "0")) {
            return Ok(());
        }
        let message = match self {
            Self::Origin | Self::Entire => "This endpoint is not implemented on this server.",
            Self::Gitea => "Gitea provider is not configured.",
            Self::Gitlab => "GitLab provider is not configured.",
            Self::Bitbucket => "Bitbucket provider is not configured.",
            Self::Github => "GitHub App name is not configured.",
        };
        Err(configuration_error(message))
    }
}

fn configuration_error(message: &str) -> Error {
    Error::with_message(
        ErrorType::GeneralServerError,
        format!("{message} Please configure VCS (Version Control System) variables in .env file."),
    )
}

fn encode(value: Value, flags: Flags) -> Result<String> {
    let value: php_std::Value = php_std::Value::from_json(&value);
    json::encode(&value, flags, json::DEFAULT_DEPTH).map_err(|_| Error::new(ErrorType::GeneralServerError))
}

fn state(ctx: &ActionContext<'_>, params: Authorize, opaque: bool) -> Result<String> {
    let project = &ctx.project().id;
    let user = ctx.user().map_or("", |user| user.id.as_str());
    let Authorize { success, failure } = params;
    let expire = Timestamp::now().unix() + 3600;
    let nonce = appwrite_core::auth::proofs::token(32)?;
    let fields = encode(json!([project, user, success, failure, expire, nonce]), Flags::NONE)?;
    let mut mac =
        Hmac::<Sha256>::new_from_slice(ctx.config().signing_key.as_bytes()).expect("HMAC accepts any key length");
    mac.update(fields.as_bytes());
    let signature = hex::encode(mac.finalize().into_bytes());
    let signed = json!({"projectId":project,"userId":user,"success":success,"failure":failure,
        "expire":expire,"nonce":nonce,"signature":signature});
    let state = if opaque {
        URL_SAFE_NO_PAD.encode(encode(signed, Flags::UNESCAPED_SLASHES)?)
    } else {
        encode(signed, Flags::NONE)?
    };
    if state.len() > 4096 {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Redirect URLs are too long to complete the installation. Please use shorter success and failure URLs.",
        ));
    }
    Ok(state)
}

fn query(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(key, value)| format!("{key}={}", urlencode(value.as_bytes()))).collect::<Vec<_>>().join("&")
}

pub(super) fn start(ctx: &ActionContext<'_>, params: Authorize, provider: Provider) -> Result<Reply> {
    provider.configured()?;
    let state = state(ctx, params, provider == Provider::Entire)?;
    let protocol = if env_or("_APP_OPTIONS_FORCE_HTTPS", "") == "disabled" { "http" } else { "https" };
    let hostname = ctx.config().platform["consoleHostname"].as_str().unwrap_or_default();
    let callback = format!("{protocol}://{hostname}/v1/vcs/{}/callback", provider.key());
    let url = match provider {
        Provider::Github => {
            let app = env_or("_APP_VCS_GITHUB_APP_NAME", "");
            if app.is_empty() || app == "0" {
                return Err(configuration_error("GitHub App name is not configured."));
            }
            let params = query(&[("state", &state), ("redirect_uri", &callback)]);
            format!("https://github.com/apps/{app}/installations/new?{params}")
        }
        Provider::Origin => {
            let scopes = &[
                "repository:contents:read",
                "repository:metadata:read",
                "repository:contents:write",
                "repository:pull_requests:read",
                "repository:pull_requests:write",
                "repository:pull_requests:reviews:read",
                "repository:pull_requests:reviews:write",
                "repository:checks:read",
                "repository:checks:write",
                "repository:members:read",
            ];
            utopia_vcs::Origin::new(ctx.provider_cache()).install_url(
                &env_or("_APP_VCS_ORIGIN_CLIENT_ID", ""),
                scopes,
                &callback,
                &state,
            )
        }
        Provider::Entire => {
            let mut adapter = utopia_vcs::Entire::new(ctx.provider_cache());
            adapter.set_endpoint(&env_or("_APP_VCS_ENTIRE_ENDPOINT", "https://us.auth.entire.io"));
            adapter.install_url(&env_or("_APP_VCS_ENTIRE_PLUGIN", ""), &callback, &state)
        }
        Provider::Gitlab => {
            let endpoint = env_or("_APP_VCS_GITLAB_ENDPOINT", "https://gitlab.com");
            let endpoint = if endpoint.is_empty() { "https://gitlab.com" } else { endpoint.trim_end_matches('/') };
            let params = query(&[
                ("client_id", &env_or("_APP_VCS_GITLAB_CLIENT_ID", "")),
                ("redirect_uri", &callback),
                ("scope", "read_user api"),
                ("state", &state),
                ("response_type", "code"),
            ]);
            format!("{endpoint}/oauth/authorize?{params}")
        }
        Provider::Gitea => {
            let endpoint = env_or("_APP_VCS_GITEA_ENDPOINT", "");
            let browser = env_or("_APP_VCS_GITEA_BROWSER_ENDPOINT", &endpoint);
            let params = query(&[
                ("client_id", &env_or("_APP_VCS_GITEA_CLIENT_ID", "")),
                ("redirect_uri", &callback),
                ("response_type", "code"),
                ("scope", "read:user read:repository write:repository read:organization read:issue write:issue"),
                ("state", &state),
            ]);
            format!("{}/login/oauth/authorize?{params}", browser.trim_end_matches('/'))
        }
        Provider::Bitbucket => {
            let params = query(&[
                ("response_type", "code"),
                ("client_id", &env_or("_APP_VCS_BITBUCKET_CLIENT_ID", "")),
                ("scope", "account repository:write pullrequest:write webhook"),
                ("state", &state),
            ]);
            format!("https://bitbucket.org/site/oauth2/authorize?{params}")
        }
    };
    let mut response = Response::with_body(StatusCode::MOVED_PERMANENTLY, "", "").with_default_content_type();
    response.add("cache-control", "no-store, no-cache, must-revalidate, max-age=0");
    response.add("pragma", "no-cache");
    response.add("location", &url);
    Ok(response)
}
