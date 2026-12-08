//! `GET /v1/sites/:siteId`: `Modules/Sites/Http/Sites/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_functions::model::{self, SITE};

use crate::READ;

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId",
    name: "getSite",
    sdk: "get",
    scopes: READ,
    usage: "site/{request.siteId}",
    action: action
);

/// `GET /v1/sites/:siteId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let (_, site) = crate::http::site_param(context).await?;
    model::one(context, &SITE, &site, context.state.hooks.site_attributes(context))
}
