use crate::http::alerts::*;

params! { spec Params {
    param!("queries", StaticQueries("MonitorsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, type, resourceType, resourceId, enabled, severity, escalationId, status, evaluatedAt, triggeredAt, search"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/monitors",
    namespace: "monitors", name: "listMonitors", sdk: "list",
    scopes: &["monitors.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "List monitors",
    description: "Get a list of the project's monitors of every type. Use queries to filter by type, resource, severity or status, and `Query.search('search', term)` to search monitor IDs, names, metrics and resources.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "monitorList")],
    serve: Php,
);
