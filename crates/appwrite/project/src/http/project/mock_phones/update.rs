use super::store;
use crate::http::project::inputs::{MockPhone, Otp};
use crate::http::project::*;
use crate::model::mock_phones::{MockNumber, OTP, UPDATED_AT};
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::datetime::Timestamp;

params! { Params {
    number: param!("number", MockPhone, "Phone number associated with the mock phone. Must be a valid E.164 formatted phone number."),
    otp: param!("otp", Otp, "One-time password (OTP) to associate with the mock phone. Must be a 6-digit numeric code."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/mock-phones/:number",
    namespace: "project",
    name: "updateProjectMockPhone", sdk: "updateMockPhone",
    scopes: &["mocks.write"],
    event: Some("mock-phones.[number].update"),
    audit: Some(Audit { event: "project.mock-phone.update", resource: "project.mock-phone/{response.number}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project mock phone",
    description: "Update a mock phone by its unique number. Use this endpoint to update the mock phone's OTP.",
    group: "mocks", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("mockNumber")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { number, otp } = params;

    let updated = store::change(ctx, &number, |numbers| {
        let position = store::position(numbers, &number)?;
        let entry = &mut numbers[position];
        entry.set(OTP.into(), otp.as_str().into());
        entry.set(UPDATED_AT.into(), Timestamp::now().into());

        Ok(entry.clone())
    })
    .await?;

    Ok(ctx.ok(&MockNumber::new(&updated, ctx.render())))
}
