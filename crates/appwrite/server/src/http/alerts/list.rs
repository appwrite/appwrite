use crate::http::alerts::*;

params! { spec Params {
    param!("queries", StaticQueries("AlertsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: monitorId, name, status, type, resourceType, resourceId, metric, resolvedAt, severity, acknowledgedAt, escalationId, search"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/alerts",
    namespace: "alerts", name: "listAlerts", sdk: "list",
    scopes: &["alerts.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "List alerts",
    description: "Get a list of the alerts the project's monitors raised, open and resolved. An alert is created when a monitor starts firing and resolved when it recovers. Use queries to filter by monitor, status, type or resource, order by `$createdAt` for the latest first, and `Query.search('search', term)` to search alert and monitor IDs, names and metrics.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "alertList")],
    serve: Php,
);
