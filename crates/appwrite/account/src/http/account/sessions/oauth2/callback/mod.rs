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
macro_rules! callback_fields {
    ($name:ident $(, $field:ident, $key:literal, $description:literal)?) => {
        params! { $name {
            project_id: param!("projectId", RequiredText(1024), "Project ID."),
            $( $field: param!($key, RequiredText(1024), $description), )?
            provider: param!("provider", ProviderName, "OAuth2 provider"),
            code: param!("code", CallbackText(2048, 0), "Authorization code."),
            state: param!("state", CallbackText(2560, 1), "Provider and application state."),
            error: param!("error", CallbackText(2048, 0), "Provider error."),
            description: param!("error_description", CallbackText(2048, 0), "Provider error description."),
            device_id: param!("device_id", CallbackText(256, 0), "Device ID."),
        } }
    };
}

callback_fields!(Fields);
callback_fields!(EnvironmentFields, environment_id, "environmentId", "Environment ID.");

pub struct Params {
    provider: String,
    query: String,
}

impl Params {
    pub const FIELDS: &'static [appwrite_core::platform::params::Field] = Fields::FIELDS;

    pub fn read(context: &mut Context) -> Result<Self> {
        let Fields { project_id, provider, .. } = Fields::read(context)?;
        Ok(Self::new(context, provider, project_id, None))
    }

    fn new(context: &Context, provider: String, project_id: String, environment: Option<String>) -> Self {
        let mut fields = context.request.params().clone();
        fields.insert("project".to_owned(), Json::String(project_id));
        if let Some(environment) = environment {
            fields.insert("environment".to_owned(), Json::String(environment));
            // PHP unset preserves the order of the remaining query parameters.
            fields.shift_remove("projectId");
            fields.shift_remove("environmentId");
        } else {
            fields.remove("projectId");
        }
        Self { provider, query: crate::url::unparse_query(&fields) }
    }
}

fn forward(context: &ActionContext<'_>, Params { provider, query }: Params) -> Response {
    let mut response =
        redirect(&format!("{}/v1/account/sessions/oauth2/{provider}/redirect?{query}", host_base(context)));
    no_cache(&mut response);
    response
}

/// A provider callback whose registered path includes the project and environment IDs.
pub struct EnvironmentCallback(Params);

impl EnvironmentCallback {
    pub const FIELDS: &'static [appwrite_core::platform::params::Field] = EnvironmentFields::FIELDS;

    pub fn read(context: &mut Context) -> Result<Self> {
        let EnvironmentFields { project_id, environment_id, provider, .. } = EnvironmentFields::read(context)?;
        Ok(Self(Params::new(context, provider, project_id, Some(environment_id))))
    }

    pub fn redirect(self, context: &ActionContext<'_>) -> Response {
        forward(context, self.0)
    }
}
