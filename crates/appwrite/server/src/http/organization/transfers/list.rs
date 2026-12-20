use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/transfers",
    namespace: "organization", name: "listProjectTransfers", sdk: "listProjectTransfers",
    scopes: &["projects.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project transfers",
    description: "Get a list of the pending transfers of projects in your organization. An owner of the organization also gets their secrets, so their links can be shared again.",
    group: "transfers", auth: ORG_AUTH, params: ListTransfers, responses: &[ok!("transferList")],
    serve: Php,
);
