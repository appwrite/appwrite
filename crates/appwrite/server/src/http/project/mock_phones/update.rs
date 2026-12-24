use crate::http::project::*;

params! { spec Params {
    param!("number", Field::NormalizedPhone, "Phone number associated with the mock phone. Must be a valid E.164 formatted phone number."),
    param!("otp", Field::Otp, "One-time password (OTP) to associate with the mock phone. Must be a 6-digit numeric code."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/mock-phones/:number",
    namespace: "project",
    name: "updateProjectMockPhone", sdk: "updateMockPhone",
    scopes: &["mocks.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project mock phone",
    description: "Update a mock phone by its unique number. Use this endpoint to update the mock phone's OTP.",
    group: "mocks", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("mockNumber")],
    serve: Php,
);
