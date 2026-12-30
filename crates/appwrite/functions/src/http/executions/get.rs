//! `GET /v1/functions/:functionId/executions/:executionId`:
//! `Modules/Functions/Http/Executions/Get.php`.

use utopia_http::{Method, Response};

use appwrite_compute::executions::store::Store;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use super::ExecutionFunctionId;
use crate::http::executions::{belongs_to, fail_when_timed_out, function, timeout};
use crate::{EXECUTIONS_READ, GROUPS, LABELS};
use appwrite_compute::model::{self, EXECUTION};

params! { Params {
    function_id: param!("functionId", ExecutionFunctionId, "Function ID."),
    execution_id: param!("executionId", ProjectUid, "Execution ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/:functionId/executions/:executionId",
    namespace: "functions",
    name: "getExecution",
    sdk: "getExecution",
    scopes: EXECUTIONS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Get execution",
    description: "Get a function execution log by its unique ID.",
    group: "executions",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("execution")],
    serve: Rust(action),
);

/// `GET /v1/functions/:functionId/executions/:executionId`: an execution of the function the
/// caller may read, `failed` once it has waited past the function's timeout and the queue
/// allowance.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        function_id,
        // The execution must belong to this function.
        execution_id,
    } = params;

    let (function, roles) = function(context, &function_id?).await?;

    let mut execution = Store::new(context).get(&context.project().id, &execution_id, roles.as_deref()).await?;
    if execution.is_empty() || !belongs_to(&execution, &function) {
        return Err(Error::new(ErrorType::ExecutionNotFound));
    }
    fail_when_timed_out(&mut execution, timeout(&function));

    model::render_one(context.render(), &EXECUTION, &execution, &[])
}
