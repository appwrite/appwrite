//! `GET /v1/users/:userId/mfa/factors`: `Modules/Users/Http/Users/MFA/Factors/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaFactorsModel;
use appwrite_core::validators::uid;

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/mfa/factors",
    name: "listUserMFAFactors",
    sdk: "listMFAFactors",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/mfa/factors`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    let model = MfaFactorsModel::of(&context.project, &user);
    Ok(context.ok(&model))
}
