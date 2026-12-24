use super::store;
use crate::http::project::inputs::MockPhone;
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    number: param!("number", MockPhone, "Phone number associated with the mock phone. Must be a valid E.164 formatted phone number."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/mock-phones/:number",
    namespace: "project",
    name: "deleteProjectMockPhone", sdk: "deleteMockPhone",
    scopes: &["mocks.write"],
    event: Some("mock-phones.[number].delete"),
    audit: Some(Audit { event: "project.mock-phone.delete", resource: "project.mock-phone/{request.number}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project mock phone",
    description: "Delete a mock phone by its unique number. This endpoint removes the mock phone and its OTP configuration from the project.",
    group: "mocks", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let number = params.number;
    store::change(ctx, &number, |numbers| {
        numbers.remove(store::position(numbers, &number)?);
        Ok(())
    })
    .await?;

    Ok(ctx.no_content())
}
