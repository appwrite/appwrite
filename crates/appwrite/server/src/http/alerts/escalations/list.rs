use crate::http::alerts::*;

params! { spec Params {
    param!("queries", StaticQueries("EscalationsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, repeat, search"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/escalations",
    namespace: "organization", name: "listEscalations", sdk: "listEscalations",
    scopes: &["escalations.read", "monitors.read"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "List escalations",
    description: "Get a list of your organization's escalations. Use `Query.search('search', term)` to search escalation IDs and names.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(200, "escalationList")],
    serve: Php,
);
