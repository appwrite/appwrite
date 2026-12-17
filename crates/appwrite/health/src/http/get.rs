use appwrite_core::Result;
use appwrite_core::platform::{Context, Group, Labels, Route};
use utopia_http::{Method, Response};

// PHP declares no SDK label, so the Health service toggle does not apply.
pub(crate) const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/health/version", namespace: "", name: "getVersion", sdk: "",
    scopes: &["public"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    action: version,
);

async fn version(context: &mut Context) -> Result<Response> {
    Ok(context.ok(&serde_json::json!({ "version": appwrite_core::VERSION })))
}
