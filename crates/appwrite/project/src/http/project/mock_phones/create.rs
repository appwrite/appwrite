use super::store;
use crate::http::project::inputs::{NewPhone, Otp};
use crate::http::project::*;
use crate::model::mock_phones::{CREATED_AT, MockNumber, OTP, PHONE, UPDATED_AT};
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::datetime::Timestamp;
use utopia_database::value::Array;

params! { Params {
    number: param!("number", NewPhone, "Phone number to associate with the mock phone. Must be a valid E.164 formatted phone number."),
    otp: param!("otp", Otp, "One-time password (OTP) to associate with the mock phone. Must be a 6-digit numeric code."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/mock-phones",
    namespace: "project",
    name: "createProjectMockPhone", sdk: "createMockPhone",
    scopes: &["mocks.write"],
    event: Some("mock-phones.[number].create"),
    audit: Some(Audit { event: "project.mock-phone.create", resource: "project.mock-phone/{response.number}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create project mock phone",
    description: "Create a new mock phone for your project. Use this endpoint to register a mock phone number and its sign-in OTP for your testers.",
    group: "mocks", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "mockNumber")],
    serve: Ready(action),
);

const LIMIT: usize = 10;

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { number, otp } = params;

    let created = store::change(ctx, &number, |numbers| {
        if numbers.len() >= LIMIT {
            return Err(Error::new(ErrorType::MockNumberLimitExceeded));
        }
        if store::position(numbers, &number).is_ok() {
            return Err(Error::new(ErrorType::MockNumberAlreadyExists));
        }

        let now = Timestamp::now();
        let mut entry = Array::default();
        entry.set(PHONE.into(), number.as_str().into());
        entry.set(OTP.into(), otp.as_str().into());
        entry.set(CREATED_AT.into(), now.into());
        entry.set(UPDATED_AT.into(), now.into());
        numbers.push(entry.clone());

        Ok(entry)
    })
    .await?;

    Ok(ctx.created(&MockNumber::new(&created, ctx.render())))
}
