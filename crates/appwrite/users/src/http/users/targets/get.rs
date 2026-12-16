//! `GET /v1/users/:userId/targets/:targetId`: `Modules/Users/Http/Users/Targets/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/targets/:targetId",
    name: "getUserTarget",
    sdk: "getTarget",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/targets/:targetId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let target_id = context.required_str("targetId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    if let Some(target) = user.targets.iter().find(|t| t.id == target_id) {
        return Ok(context.ok(&TargetModel { target }));
    }
    Err(Error::new(ErrorType::UserTargetNotFound))
}
