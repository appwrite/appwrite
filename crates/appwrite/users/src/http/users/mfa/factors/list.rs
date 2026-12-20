//! `GET /v1/users/:userId/mfa/factors`: `Modules/Users/Http/Users/MFA/Factors/XList.php`.

use crate::READ;
use crate::base;
use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaFactorsModel;
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/mfa/factors",
    name: "listUserMFAFactors",
    sdk: "listMFAFactors",
    scopes: READ,
    summary: "List factors",
    description: "/docs/references/users/list-mfa-factors.md",
    group: "mfa",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("mfaFactors")],
    sdk_aliases: &[("listMfaFactors", "1.8.0")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/mfa/factors`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let model = MfaFactorsModel::of(context.project(), &user);
    Ok(context.ok(&model))
}
