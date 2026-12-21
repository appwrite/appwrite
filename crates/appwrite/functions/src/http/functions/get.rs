//! `GET /v1/functions/:functionId`: `Modules/Functions/Http/Functions/Get.php`.

use crate::unported::Unported;
use appwrite_compute::model::{self, FUNCTION};
use appwrite_core::platform::params::{Input, Parameter, ProjectUid};
use appwrite_core::platform::{ActionContext, Context, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS, READ};

/// V16 computes schedule runs in PHP. Hand these requests off before validating the ID.
pub struct FunctionId;

impl Parameter for FunctionId {
    fn metadata(&self) -> serde_json::Value {
        ProjectUid.metadata()
    }
}

impl Input for FunctionId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        if context.render().before(1, 4, 0) {
            return Err(appwrite_core::unported::refuse(context, Unported::ScheduleRuns));
        }
        ProjectUid.read(context, name)
    }
}

params! { Params {
    function_id: param!("functionId", FunctionId, "Function ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/:functionId",
    namespace: "functions",
    name: "getFunction",
    sdk: "get",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Get function",
    description: "Get a function by its unique ID.",
    group: "functions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("function")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { function_id } = params;

    let db = context.db()?;

    let function = crate::http::find_function(&db, &function_id).await?;

    model::render_one(context.render(), &FUNCTION, &function, context.function_attributes())
}
