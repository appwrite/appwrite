use crate::http::presences::*;

params! { spec Params {
    param!("queries", StaticQueries("PresencesQueries"), "Array of query strings generated using the Query class provided by the SDK."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("ttl", Field::Ttl, "TTL (seconds) for caching list responses. Responses are stored in an in-memory key-value cache, keyed per project, collection, schema version (attributes and indexes), caller authorization roles, and the exact query — so users with different permissions never share cached entries. Schema changes invalidate cached entries automatically; document writes do not, so choose a TTL you are comfortable serving as stale data. Set to 0 to disable caching. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/presences",
    namespace: "presences", name: "listPresences", sdk: "list",
    scopes: &["presences.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List presences",
    description: "/docs/references/presences/list.md",
    group: "presences", auth: &["Admin", "Key", "Session", "JWT"],
    params: Params, responses: &[ok!("presenceList")],
    serve: Php,
);
