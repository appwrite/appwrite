use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/mock-phones/:number",
    namespace: "project",
    name: "getProjectMockPhone", sdk: "getMockPhone",
    scopes: &["mocks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project mock phone",
    description: "Get a mock phone by its unique number. This endpoint returns the mock phone's OTP.",
    group: "mocks", auth: &["Admin","Key"],
    params: GetMockPhoneParams, responses: &[ok!("mockNumber")],
    serve: Php,
);
