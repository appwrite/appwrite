use crate::{HealthStatus, HealthStatusList};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::unported::Reason;
use appwrite_core::{Result, ok, params, route, shadow};
use utopia_http::Method;

params! { Params {} }

#[derive(Clone, Copy)]
struct ShadowUsageProbe;

impl Reason for ShadowUsageProbe {
    fn name(self) -> &'static str {
        "health-usage-shadow"
    }

    fn message(self) -> &'static str {
        "Shadow requests cannot contact the usage store."
    }
}

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/usage", namespace: "", name: "getUsage", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get usage storage health",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthStatusList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let enabled = ctx.config().edition == "cloud" || ctx.config().usage_stats;
    if enabled && (ctx.is_shadow() || shadow::dry_run().is_some()) {
        return Err(ctx.refuse(ShadowUsageProbe));
    }

    let name = if enabled {
        ctx.check_usage_health().await?;
        "Usage.ClickHouse"
    } else {
        "Usage.ClickHouse (disabled)"
    };
    let statuses = vec![HealthStatus { name: name.into(), ping: 0, status: "pass" }];
    Ok(ctx.ok(&HealthStatusList { total: statuses.len(), statuses }))
}
