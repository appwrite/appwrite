use crate::{HealthStatus, HealthStatusList};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use std::time::Instant;
use utopia_http::Method;

params! { Params {} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/pubsub", namespace: "", name: "getPubSub", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get pubsub",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthStatusList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let start = Instant::now();
    ctx.pubsub_health().await?;
    let ping = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;

    let statuses = vec![HealthStatus { name: "PubSub (pubsub)".into(), ping, status: "pass" }];
    Ok(ctx.ok(&HealthStatusList { total: statuses.len(), statuses }))
}
