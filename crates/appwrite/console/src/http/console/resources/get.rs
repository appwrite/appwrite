use crate::http::console::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/resources",
    namespace: "console", name: "getResource", sdk: "getResource",
    scopes: &["projects.read"], groups: &[Group::Api, Group::Projects],
    labels: Labels {
        abuse: &[Limit::attempts(&[Part::ProjectId, Part::UserId, Part::Url], 120, 60)],
        ..Labels::NONE
    },
    summary: "Check resource ID availability", description: "Check if a resource ID is available.",
    auth: &["Admin"], params: Resource, responses: &[(204, "none")],
    serve: Php,
);
