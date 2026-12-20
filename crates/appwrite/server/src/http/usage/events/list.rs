use crate::http::usage::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/usage/events",
    namespace: "usage", name: "listEvents", sdk: "listEvents",
    scopes: &["usage.read"], groups: &[Group::Api, Group::Usage], labels: READ,
    summary: "List usage events",
    description: "Aggregate usage event metrics. `metrics[]` (1-10) is required; the response always contains one entry per requested metric, each with its own `points[]` time series.\n\n**Two response shapes**:\n- Omit `interval` for a flat top-N table — one point per dimension combination, no time axis. Useful for \"top 10 paths by bandwidth in the last 7 days\".\n- Pass `interval` (`1m`, `15m`, `30m`, `1h`, `1d`) for a time series — one point per (time bucket × dimension combination).\n\n`dimensions[]` breaks each point down by one or more attributes. `queries[]` filters the underlying events using standard Utopia query syntax. Pass multiple metrics to render stacked charts in one round-trip. When `startAt` is omitted, the default window adapts to `interval` (or 7d when interval is omitted).",
    group: "events", auth: &["Admin", "Key"], preview_only_platforms: &["server"],
    params: Events, responses: &[ok!("usageEventList")],
    serve: Php,
);
