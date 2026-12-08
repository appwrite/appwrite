//! `GET /v1/sites/:siteId/variables/:variableId`: `Modules/Sites/Http/Variables/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_functions::model::{self, VARIABLE};

use crate::READ;
use crate::http::{is_text, sequence, uid};

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId/variables/:variableId",
    name: "getVariable",
    sdk: "getVariable",
    scopes: READ,
    usage: "site/{request.siteId}",
    action: action
);

/// `GET /v1/sites/:siteId/variables/:variableId`: a variable of the site.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let site_id = context.required_str("siteId", &uid(&db))?;
    let variable_id = context.required_str("variableId", &uid(&db))?;
    let site = crate::http::site(&db, &site_id).await?;
    let variable = db.get_document("variables", &variable_id, Vec::new(), false).await?;
    if variable.is_empty()
        || !is_text(&variable, "resourceInternalId", &sequence(&site))
        || !is_text(&variable, "resourceType", "site")
    {
        return Err(Error::new(ErrorType::VariableNotFound));
    }
    model::one(context, &VARIABLE, &variable, &[])
}
