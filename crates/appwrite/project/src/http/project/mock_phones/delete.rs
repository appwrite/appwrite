use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/mock-phones/:number",
    namespace: "project",
    name: "deleteProjectMockPhone", sdk: "deleteMockPhone",
    scopes: &["mocks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project mock phone",
    description: "Delete a mock phone by its unique number. This endpoint removes the mock phone and its OTP configuration from the project.",
    group: "mocks", auth: &["Admin","Key"], content_type: "",
    params: GetMockPhoneParams, responses: &[(204, "none")],
    serve: Php,
);
