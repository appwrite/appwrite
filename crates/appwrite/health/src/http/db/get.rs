use crate::HealthStatus;
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use serde::Serialize;
use std::time::Instant;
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
    let pools = ctx.database_health_pools();
    let mut statuses = Vec::with_capacity(pools.len());
    let mut failures = Vec::new();

    for pool in pools {
        let start = Instant::now();
        if !ctx.ping_database_pool(&pool).await {
            failures.push(pool);
            continue;
        }
        let ping = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;
        let service = if pool == "console" { "Console.DB" } else { "Projects.DB" };
        statuses.push(HealthStatus { name: format!("{service} ({pool})"), ping, status: "pass" });
    }
    if !failures.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("DB failure on: {}", failures.join(", ")),
        ));
    }

    Ok(ctx.ok(&HealthStatusList { total: statuses.len(), statuses }))
}
