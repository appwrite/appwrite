//! `GET /v1/account/mfa/factors`: `Modules/Account/Http/Account/MFA/Factors/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::User;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaFactorsModel;

use crate::{ACCOUNT, GROUPS_MFA};

pub const ROUTE: Route = route!(
    GET "/v1/account/mfa/factors",
    name: "listMFAFactors",
    sdk: "listMfaFactors",
    scopes: ACCOUNT,
    groups: GROUPS_MFA,
    action: action
);

/// `GET /v1/account/mfa/factors`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let model = match context.roles_user() {
        Some(user) => MfaFactorsModel::of(&context.project, user),
        None => MfaFactorsModel::of(&context.project, &User::default()),
    };
    Ok(context.ok(&model))
}
