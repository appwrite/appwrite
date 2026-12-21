use crate::HealthStatus;
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use serde::Serialize;
use utopia_http::Method;

params! { Params {} }

#[derive(Serialize)]
struct HealthStatusList {
    total: usize,
    statuses: Vec<HealthStatus>,
}

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/db", namespace: "", name: "getDB", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get DB",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthStatusList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let pools = ctx.database_health().await?;

    let mut statuses = Vec::with_capacity(pools.len());
    for (pool, ping) in pools {
        let service = if pool == "console" { "Console.DB" } else { "Projects.DB" };
        statuses.push(HealthStatus { name: format!("{service} ({pool})"), ping, status: "pass" });
    }

    Ok(ctx.ok(&HealthStatusList { total: statuses.len(), statuses }))
}
