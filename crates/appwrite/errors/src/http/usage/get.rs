use appwrite_core::platform::params::OptionalUid;
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_database::datetime::Timestamp;
use utopia_http::Method;

use crate::http::inputs::Choice;
use crate::model::Usage;
use crate::store::{self, Store};

const PERIODS: &[&str] = &["24h", "7d", "30d"];
const INTERVALS: &[&str] = &["1h", "1d"];

params! { Params {
    issue: param!("issueId", OptionalUid, "Only the events of this issue. All the project's events when empty."),
    period: param!("period", Choice(PERIODS, "ErrorUsagePeriod"), "How far back the series goes."),
    interval: param!("interval", Choice(INTERVALS, "ErrorUsageInterval"), "How long each point of the series is."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/usage",
    namespace: "errors", name: "getUsage", sdk: "getUsage",
    scopes: &["errors.read"], groups: &[Group::Api, Group::Errors], labels: Labels::NONE,
    summary: "Get errors usage",
    description: "/docs/references/errors/get-usage.md",
    group: "usage", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorUsage")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { issue, period, interval } = params;

    let step: i64 = if interval == "1d" { 86_400 } else { 3_600 };
    let days: i64 = match period.as_str() {
        "7d" => 7,
        "30d" => 30,
        _ => 1,
    };
    let buckets = days * 86_400 / step;
    let now = Timestamp::now().unix();
    let first = now - now.rem_euclid(step) - (buckets - 1) * step;
    let since = Timestamp::parse(&format!("@{first}")).map(|at| at.format()).unwrap_or_default();

    let project = ctx.project().sequence.clone();
    let issue = Some(issue.as_str()).filter(|issue| !issue.is_empty());
    let rows = Store::new(ctx.errors_clickhouse()?, &project).usage(issue, &since, step).await?;
    let series = store::series(rows, first, buckets, step);
    let total = series.iter().map(|point| point.value).sum();

    Ok(ctx.ok(&Usage { total, series }))
}
