//! `DELETE /v1/messaging/providers/:providerId`: `Modules/Messaging/Http/Providers/Delete.php`.

use utopia_http::Response;

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::PROVIDERS_WRITE;

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/providers/:providerId",
    name: "deleteProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].delete",
    audit: ("provider.delete", "provider/{request.providerId}"),
    resource: "providers",
    summary: "Delete provider",
    description: "/docs/references/messaging/delete-provider.md",
    group: "providers",
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let provider = db.get_document("providers", &params.provider_id, Vec::new(), false).await?;
    if provider.is_empty() {
        return Err(Error::new(ErrorType::ProviderNotFound));
    }

    context.commit();
    db.delete_document("providers", provider.id()).await?;
    context.event_param("providerId", provider.id());

    Ok(context.no_content())
}
