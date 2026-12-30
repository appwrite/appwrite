use super::store;
use crate::http::project::*;
use crate::model::mock_phones::{MockNumber, MockNumberList};
use appwrite_core::Result;
use appwrite_core::platform::params::LimitOffset;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {
    queries: param!("queries", LimitOffset, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit and offset"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/mock-phones",
    namespace: "project",
    name: "listProjectMockPhones", sdk: "listMockPhones",
    scopes: &["mocks.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project mock phones",
    description: "Get a list of all mock phones in the project. This endpoint returns an array of all mock phones and their OTPs.",
    group: "mocks", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("mockNumberList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        queries,
        total,
    } = params;

    let numbers = store::all(&ctx.project().document);
    let total = if total { numbers.len() } else { 0 };
    let mock_numbers = queries.of(numbers).iter().map(MockNumber::listed).collect();

    Ok(ctx.ok(&MockNumberList { total, mock_numbers }))
}
