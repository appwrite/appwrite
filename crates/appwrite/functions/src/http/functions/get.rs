//! `GET /v1/functions/:functionId`: `Modules/Functions/Http/Functions/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::READ;
use appwrite_compute::model::{self, FUNCTION};

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId",
    name: "getFunction",
    sdk: "get",
    scopes: READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    crate::http::functions::refuse_old_formats(context)?;
    let function = crate::http::function(context).await?;
    model::one(context, &FUNCTION, &function, context.state.hooks.function_attributes(context))
}
