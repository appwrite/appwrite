use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/mock-phones",
    namespace: "project",
    name: "listProjectMockPhones", sdk: "listMockPhones",
    scopes: &["mocks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project mock phones",
    description: "Get a list of all mock phones in the project. This endpoint returns an array of all mock phones and their OTPs.",
    group: "mocks", auth: &["Admin","Key"],
    params: PageParams, responses: &[ok!("mockNumberList")],
    serve: Php,
);
