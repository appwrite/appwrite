//! The callback a provider sends the person back to (`Sessions/OAuth2/Callback`): it forwards
//! what the provider sent to the redirect on the same host, as a `GET` (a provider that answers
//! with a form post, such as Apple, posts here).

pub mod create;
pub mod get;

use serde_json::Value as Json;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::{Context, Group};

use super::{host_base, no_cache, provider_param, redirect};

/// `['account']`: no `api` hook runs, so no project, user or abuse check either.
pub(crate) const GROUPS: &[Group] = &[Group::Account];

/// The params the callback and the redirect take after `provider`, validated in their order.
pub(crate) fn params(context: &Context) -> Result<[String; 5]> {
    let code = context.optional_str("code", "", &Text::with_min(2048, 0))?.unwrap_or_default();
    // 512 more for the app's state: 256 printable ASCII chars, at most doubled by JSON escaping.
    let state = context.optional_str("state", "", &Text::new(2048 + 512))?.unwrap_or_default();
    let error = context.optional_str("error", "", &Text::with_min(2048, 0))?.unwrap_or_default();
    let description = context.optional_str("error_description", "", &Text::with_min(2048, 0))?.unwrap_or_default();
    let device_id = context.optional_str("device_id", "", &Text::with_min(256, 0))?.unwrap_or_default();
    Ok([code, state, error, description, device_id])
}

/// The callback: every param the request carries, with `projectId` as `project`, on to
/// `/v1/account/sessions/oauth2/{provider}/redirect`.
pub(crate) async fn forward(context: &mut Context) -> Result<Response> {
    let project_id = context.required_str("projectId", &Text::new(1024))?;
    let provider = provider_param(context)?;
    params(context)?;

    let mut params = context.request.params().clone();
    params.insert("project".to_owned(), Json::String(project_id));
    params.remove("projectId");
    let query = crate::url::unparse_query(&params);
    let mut response = redirect(&format!(
        "{}/v1/account/sessions/oauth2/{provider}/redirect?{query}",
        host_base(&ActionContext::new(context))
    ));
    no_cache(&mut response);
    Ok(response)
}
