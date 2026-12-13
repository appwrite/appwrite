//! `GET /v1/functions/:functionId/variables/:variableId`: `Modules/Functions/Http/Variables/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;
use appwrite_compute::model::{self, VARIABLE};
use appwrite_core::database::documents::{is_text, sequence_text};
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId/variables/:variableId",
    name: "getVariable",
    sdk: "getVariable",
    scopes: READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId/variables/:variableId`: a variable of the function.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let function_id = context.required_str("functionId", &uid_for(&db))?;
    let variable_id = context.required_str("variableId", &uid_for(&db))?;
    let function = db.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    let variable = db.get_document("variables", &variable_id, Vec::new(), false).await?;
    if variable.is_empty()
        || !is_text(&variable, "resourceInternalId", &sequence_text(&function))
        || !is_text(&variable, "resourceType", "function")
    {
        return Err(Error::new(ErrorType::VariableNotFound));
    }
    model::one(context, &VARIABLE, &variable, &[])
}
