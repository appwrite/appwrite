//! PHP-served usage metrics. Events and gauges expose different dimensions.
use appwrite_core::platform::params::Parameter;
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

enum Field {
    Metrics(&'static str),
    Queries,
    Interval,
    Dimensions(&'static str, &'static [&'static str], usize),
    Datetime,
    OrderBy,
    OrderDir,
    Limit,
    Offset,
    Aggregate,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Metrics(example) => {
                json!({"validator":"Text","max":255,"arrayMax":10,"default":[],"example":example})
            }
            Self::Queries => json!({"validator":"Text","max":4096,"arrayMax":10,"default":[],"optional":true}),
            Self::Interval => json!({
                "validator":"WhiteList","strict":false,"values":["1m","15m","30m","1h","1d"],"enum":{"name":"UsageInterval","map":{"1m":"One Minute","15m":"Fifteen Minutes","30m":"Thirty Minutes","1h":"One Hour","1d":"One Day"}},
                "nullable":true,"optional":true,"default":null
            }),
            Self::Dimensions(name, values, max) => json!({
                "validator":"WhiteList","values":values,"strict":true,"arrayMax":max,"enum":{"name":name},"optional":true,"default":[]
            }),
            Self::Datetime => json!({"validator":"Datetime","default":"","optional":true}),
            Self::OrderBy => {
                json!({"validator":"WhiteList","strict":false,"values":["time","value"],"enum":{"name":"UsageOrderBy"},"default":"time","optional":true})
            }
            Self::OrderDir => {
                json!({"validator":"WhiteList","strict":false,"values":["asc","desc"],"enum":{"name":"UsageOrderDirection"},"default":"desc","optional":true})
            }
            Self::Limit => json!({"validator":"Range","min":1,"max":5000,"default":500,"optional":true}),
            Self::Offset => json!({"validator":"Range","min":0,"max":100000,"default":0,"optional":true}),
            Self::Aggregate => {
                json!({"validator":"WhiteList","strict":false,"values":["last","max"],"default":"last","optional":true})
            }
        }
    }
}

const READ: Labels = Labels { abuse: &[Limit::attempts(&[Part::ProjectId, Part::Url], 60, 60)], ..Labels::NONE };

const EVENTS_DIMENSIONS: &[&str] = &[
    "path",
    "method",
    "status",
    "service",
    "resourceType",
    "country",
    "continentCode",
    "city",
    "region",
    "hostname",
    "ip",
    "osName",
    "clientType",
    "clientName",
    "deviceName",
    "sdk",
    "sdkVersion",
    "resourceId",
    "protocol",
    "accept",
    "acceptLanguage",
    "queryKeys",
    "postalCode",
    "latitude",
    "longitude",
    "timeZone",
    "weatherCode",
    "isp",
    "autonomousSystemNumber",
    "autonomousSystemOrganization",
    "connectionType",
    "connectionUsageType",
    "connectionOrganization",
];

params! { spec Events {
    param!("metrics", Field::Metrics("[\"network.requests\"]"), "One to ten metric names. Single-metric callers pass a one-element array."),
    param!("queries", Field::Queries, "Up to 10 filter queries in Utopia syntax. Allowed attributes, also published as the `UsageEventDimension` enum: path, method, status, service, resourceType, resourceId, country, continentCode, city, region, hostname, ip, osName, clientType, clientName, deviceName, sdk, sdkVersion, protocol, accept, acceptLanguage, queryKeys, postalCode, latitude, longitude, timeZone, weatherCode, isp, autonomousSystemNumber, autonomousSystemOrganization, connectionType, connectionUsageType, connectionOrganization. Allowed methods: equal, notEqual, contains, startsWith, endsWith, isNull, isNotNull. Example: `queries[]=equal(\"resourceType\", [\"bucket\"])`."),
    param!("interval", Field::Interval, "Time interval size. Omit (null) for a flat aggregate over the whole window. Allowed: 1m, 15m, 30m, 1h, 1d."),
    param!("dimensions", Field::Dimensions("UsageEventDimension", EVENTS_DIMENSIONS, 10), "Break-down dimensions (max 10). Allowed: path, method, status, service, resourceType, country, continentCode, city, region, hostname, ip, osName, clientType, clientName, deviceName, sdk, sdkVersion, resourceId, protocol, accept, acceptLanguage, queryKeys, postalCode, latitude, longitude, timeZone, weatherCode, isp, autonomousSystemNumber, autonomousSystemOrganization, connectionType, connectionUsageType, connectionOrganization."),
    param!("startAt", Field::Datetime, "Range start in ISO 8601. Defaults adapt to interval (7d for the no-interval aggregate)."),
    param!("endAt", Field::Datetime, "Range end in ISO 8601. Defaults to the current time."),
    param!("orderBy", Field::OrderBy, "Column to order by. Allowed: time, value. Default time when an interval is set; otherwise value."),
    param!("orderDir", Field::OrderDir, "Sort direction: asc or desc. Default desc — paired with the default limit, returns the most recent / highest-value groups first."),
    param!("limit", Field::Limit, "Maximum rows to return (1-5000)."),
    param!("offset", Field::Offset, "Pagination offset (0-100000)."),
} }

const GAUGES_DIMENSIONS: &[&str] = &["resourceId", "service", "resourceType", "ordinal"];

params! { spec Gauges {
    param!("metrics", Field::Metrics("[\"files.storage\"]"), "One to ten metric names. Single-metric callers pass a one-element array."),
    param!("queries", Field::Queries, "Up to 10 filter queries in Utopia syntax. Allowed attributes, also published as the `UsageGaugeDimension` enum: service, resourceType, resourceId, ordinal. Allowed methods: equal, notEqual, isNull, isNotNull. Example: `queries[]=equal(\"resourceType\", [\"bucket\"])`."),
    param!("interval", Field::Interval, "Time interval size. Omit (null) for a flat aggregate over the whole window. Allowed: 1m, 15m, 30m, 1h, 1d."),
    param!("dimensions", Field::Dimensions("UsageGaugeDimension", GAUGES_DIMENSIONS, 2), "Break-down dimensions. Allowed: resourceId, service, resourceType, ordinal."),
    param!("startAt", Field::Datetime, "Range start in ISO 8601. Defaults to endAt - 7d."),
    param!("endAt", Field::Datetime, "Range end in ISO 8601. Defaults to the current time."),
    param!("orderBy", Field::OrderBy, "Column to order by. Allowed: time, value. Default time."),
    param!("orderDir", Field::OrderDir, "Sort direction: asc or desc. Default desc — paired with the default limit, this returns the most recent groups first. Pass asc for chronological charting."),
    param!("limit", Field::Limit, "Maximum rows to return (1-5000)."),
    param!("offset", Field::Offset, "Pagination offset (0-100000)."),
    param!("aggregate", Field::Aggregate, "How to combine the samples in each bucket. `last` (default) returns the latest reading — the right answer for a snapshot such as storage. `max` returns the highest reading, which is what a sampled level series needs: peak concurrent realtime connections is the max of `realtime.connections` over the window."),
} }

pub mod events;
pub mod gauges;

pub(crate) const ROUTES: &[Route] = &[events::list::ROUTE, gauges::list::ROUTE];
