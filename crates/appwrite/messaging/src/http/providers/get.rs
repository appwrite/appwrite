//! `GET /v1/messaging/providers/:providerId`: `Modules/Messaging/Http/Providers/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::PROVIDERS_READ;
use crate::model::Provider;

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/providers/:providerId",
    name: "getProvider",
    scopes: PROVIDERS_READ,
    resource: "providers",
    summary: "Get provider",
    description: "Get a provider by its unique ID.\n",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let provider = documents::get::<Provider>(&db, "providers", &params.provider_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::ProviderNotFound))?;
    Ok(context.ok(&provider))
}
