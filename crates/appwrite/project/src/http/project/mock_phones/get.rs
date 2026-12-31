use super::store;
use crate::http::project::inputs::MockPhone;
use crate::http::project::*;
use crate::model::mock_phones::MockNumber;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {
    number: param!("number", MockPhone, "Phone number associated with the mock phone. Must be a valid E.164 formatted phone number."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/mock-phones/:number",
    namespace: "project",
    name: "getProjectMockPhone", sdk: "getMockPhone",
    scopes: &["mocks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project mock phone",
    description: "Get a mock phone by its unique number. This endpoint returns the mock phone's OTP.",
    group: "mocks", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("mockNumber")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { number } = params;

    let numbers = store::all(&ctx.project().document);
    let position = store::position(&numbers, &number)?;

    Ok(ctx.ok(&MockNumber::new(&numbers[position], ctx.render())))
}
