//! `GET /v1/functions/:functionId/executions/:executionId`:
//! `Modules/Functions/Http/Executions/Get.php`.

use utopia_database::validator::uid::Uid;
use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::EXECUTIONS_READ;
use crate::http::executions::{belongs_to, fail_when_timed_out, function, timeout};
use appwrite_compute::model::{self, EXECUTION};

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId/executions/:executionId",
    name: "getExecution",
    sdk: "getExecution",
    scopes: EXECUTIONS_READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId/executions/:executionId`: an execution of the function the
/// caller may read, `failed` once it has waited past the function's timeout and the queue
/// allowance.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let execution_id = context.required_str("executionId", &Uid::new(db.max_uid_length()))?;
    let (function, roles) = function(context).await?;
    let mut execution = context.state.executions.get(&context.project.id, &execution_id, roles.as_deref()).await?;
    if execution.is_empty() || !belongs_to(&execution, &function) {
        return Err(Error::new(ErrorType::ExecutionNotFound));
    }
    fail_when_timed_out(&mut execution, timeout(&function));
    model::one(context, &EXECUTION, &execution, &[])
}
