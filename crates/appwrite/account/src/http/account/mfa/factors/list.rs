//! `GET /v1/account/mfa/factors`: `Modules/Account/Http/Account/MFA/Factors/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::User;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaFactorsModel;
use appwrite_core::{ok, params};

use crate::{ACCOUNT, GROUPS_MFA};

params! { Params {} }

pub const ROUTE: Route = route!(
    GET "/v1/account/mfa/factors",
    name: "listMFAFactors",
    sdk: "listMfaFactors",
    scopes: ACCOUNT,
    groups: GROUPS_MFA,
    summary: "List factors",
    description: "/docs/references/account/list-mfa-factors.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("mfaFactors")],
    sdk_current: "listMFAFactors",
    sdk_aliases: &[("listMfaFactors", "1.8.0")],
    serve: Rust(action)
);

/// `GET /v1/account/mfa/factors`.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let model = match context.roles_user() {
        Some(user) => MfaFactorsModel::of(context.project(), user),
        None => MfaFactorsModel::of(context.project(), &User::default()),
    };
    Ok(context.ok(&model))
}
