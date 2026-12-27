use crate::HealthStatus;
use appwrite_core::geo::Record;
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use std::time::Instant;
use utopia_http::Method;

params! { Params {} }

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/geo", namespace: "", name: "getGeo", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get geo",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthStatus")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let start = Instant::now();
    if Record::lookup([8, 8, 8, 8].into()).is_none() {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Geo database has no answer"));
    }
    let ping = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;

    Ok(ctx.ok(&HealthStatus { name: "geo".into(), ping, status: "pass" }))
}
