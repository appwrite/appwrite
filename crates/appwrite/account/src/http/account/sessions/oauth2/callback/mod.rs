//! The callback a provider sends the person back to (`Sessions/OAuth2/Callback`): it forwards
//! what the provider sent to the redirect on the same host, as a `GET` (a provider that answers
//! with a form post, such as Apple, posts here).

pub mod create;
pub mod get;

use serde_json::Value as Json;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::platform::params::{Input, Parameter, RequiredText};
use appwrite_core::platform::{ActionContext, Context, Group};
use appwrite_core::{Result, params};

use super::{ProviderName, host_base, no_cache, redirect};

/// `['account']`: no `api` hook runs, so no project, user or abuse check either.
pub(crate) const GROUPS: &[Group] = &[Group::Account];

pub(crate) struct CallbackText(pub usize, pub usize);

impl Input for CallbackText {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(self.0, self.1))?.unwrap_or_default())
    }
}

impl Parameter for CallbackText {
    fn metadata(&self) -> Json {
        serde_json::json!({"validator":"Text","max":self.0,"min":self.1,"default":"","optional":true})
    }
}

// Both callbacks validate in PHP order. Preserve the original provider fields, including
// extensions and omitted defaults, when forwarding a form post as a GET.
params! { Fields {
    project_id: param!("projectId", RequiredText(1024), "Project ID."),
    provider: param!("provider", ProviderName, "OAuth2 provider"),
    code: param!("code", CallbackText(2048, 0), "Authorization code."),
    state: param!("state", CallbackText(2560, 1), "Provider and application state."),
    error: param!("error", CallbackText(2048, 0), "Provider error."),
    description: param!("error_description", CallbackText(2048, 0), "Provider error description."),
    device_id: param!("device_id", CallbackText(256, 0), "Device ID."),
} }

pub struct Params {
    provider: String,
    query: String,
}

impl Params {
    pub const FIELDS: &'static [appwrite_core::platform::params::Field] = Fields::FIELDS;

    pub fn read(context: &mut Context) -> Result<Self> {
        let Fields { project_id, provider, .. } = Fields::read(context)?;
        let mut fields = context.request.params().clone();
        fields.insert("project".to_owned(), Json::String(project_id));
        fields.remove("projectId");
        Ok(Self { provider, query: crate::url::unparse_query(&fields) })
    }
}

fn forward(context: &ActionContext<'_>, Params { provider, query }: Params) -> Response {
    let mut response =
        redirect(&format!("{}/v1/account/sessions/oauth2/{provider}/redirect?{query}", host_base(context)));
    no_cache(&mut response);
    response
}
