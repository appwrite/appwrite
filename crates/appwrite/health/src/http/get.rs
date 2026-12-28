use crate::HealthStatus;
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health", namespace: "", name: "get", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get HTTP",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthStatus")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    Ok(ctx.ok(&HealthStatus { name: "http".into(), ping: 0, status: "pass" }))
}
