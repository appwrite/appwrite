//! `GET /v1/messaging/providers/:providerId`: `Modules/Messaging/Http/Providers/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::PROVIDERS_READ;
use crate::model::{self, PROVIDER};
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/messaging/providers/:providerId",
    name: "getProvider",
    scopes: PROVIDERS_READ,
    resource: "providers",
    action: action
);

/// `GET /v1/messaging/providers/:providerId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let provider_id = context.required_str("providerId", &uid_for(&db))?;

    let provider = db.get_document("providers", &provider_id, Vec::new(), false).await?;
    if provider.is_empty() {
        return Err(Error::new(ErrorType::ProviderNotFound));
    }
    model::one(&PROVIDER, &provider)
}
