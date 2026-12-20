use crate::http::project::*;

params! { spec Params {
    param!("number", Field::Phone, "Phone number to associate with the mock phone. Must be a valid E.164 formatted phone number."),
    param!("otp", Field::Otp, "One-time password (OTP) to associate with the mock phone. Must be a 6-digit numeric code."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/mock-phones",
    namespace: "project",
    name: "createProjectMockPhone", sdk: "createMockPhone",
    scopes: &["mocks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project mock phone",
    description: "Create a new mock phone for your project. Use this endpoint to register a mock phone number and its sign-in OTP for your testers.",
    group: "mocks", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "mockNumber")],
    serve: Php,
);
