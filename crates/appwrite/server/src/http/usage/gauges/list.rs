use crate::http::usage::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/usage/gauges",
    namespace: "usage", name: "listGauges", sdk: "listGauges",
    scopes: &["usage.read"], groups: &[Group::Api, Group::Usage], labels: READ,
    summary: "List usage gauges",
    description: "Aggregate usage gauge snapshots. Gauges are point-in-time values (storage totals, resource counts, …); each point carries the latest snapshot in its interval via `argMax(value, time)`. `metrics[]` (1-10) is required; the response always contains one entry per requested metric, each with its own `points[]` time series.\n\nA metric with no stored samples in the window returns an empty `points[]`. A metric that really did read zero returns a point whose `value` is `0`, so \"no such series\" and \"a genuine zero\" are different answers.\n\n**Two response shapes**:\n- Omit `interval` for a flat top-N table — `argMax(value, time)` per dimension combination over the whole window, no time axis. Useful for \"top 10 resources by current storage\".\n- Pass `interval` (`1m`, `15m`, `30m`, `1h`, `1d`) for a time series — one snapshot per (time bucket × dimension combination).\n\n`dimensions[]` breaks each point down by resource, service, resource type, or ordinal. `queries[]` filters rows using standard Utopia query syntax. Pass multiple metrics to render stacked charts in one round-trip. When `startAt` is omitted, the default window adapts to interval (or 7d when interval is omitted).\n\n`aggregate` selects how the samples in a bucket are combined: `last` (default) is the latest reading — correct for a snapshot such as storage — while `max` is the highest reading. Use `max` for a sampled level series: peak concurrent realtime connections is `metrics[]=realtime.connections&aggregate=max`, at whatever `interval` the chart needs, since the peak of a set of samples is just the max of their per-bucket maxima. `realtime.connections` is served only here - it is a concurrency level, not a countable event, so `/v1/usage/events` rejects it.",
    group: "gauges", auth: &["Admin", "Key"], preview_only_platforms: &["server"],
    params: Gauges, responses: &[ok!("usageGaugeList")],
    serve: Php,
);
