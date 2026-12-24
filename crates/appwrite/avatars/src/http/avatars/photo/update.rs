use utopia_http::Method;

use appwrite_core::database::documents::User;
use appwrite_core::platform::{ActionContext, Audit, Reply, Route};
use appwrite_core::response::AccountModel;
use appwrite_core::{Result, params, route};

use crate::http::avatars::params::{Photo, UserId};
use crate::http::avatars::photo::target;
use crate::http::avatars::{AUTH, GROUPS, USER_PHOTO};
use crate::photos::{self, Owner};

params! { Params {
    file: param!("file", Photo, "Binary image file of at most 5MB. Allowed file types are png, jpg, jpeg, and webp."),
    user_id: param!("userId", UserId, "User ID whose photo to change. Needs the `users.write` scope. Defaults to the currently authenticated user."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/avatars/photo",
    namespace: "avatars", name: "updatePhoto", sdk: "updatePhoto",
    scopes: &["avatars.write", "users.write"],
    event: Some("users.[userId].update.avatar"),
    // The response is the user whose photo changed, who may not be the caller.
    audit: Some(Audit { event: "user.update", resource: "user/{response.$id}" }),
    groups: GROUPS, labels: USER_PHOTO,
    summary: "Update photo",
    description: "Update the profile photo of the currently authenticated user, or of the user passed as `userId`. Setting another user's photo needs the `users.write` scope, so only API keys and Console admins can pass `userId`. The uploaded image takes priority over every other photo source, including OAuth2 identity photos, Gravatar, and Libravatar. Updating an already customized photo replaces it. The image must be at most 5MB and is sent in a single request.",
    auth: AUTH, method_type: "upload", content_type: "application/json",
    params: Params, responses: &[(200, "account")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { file, user_id } = params;
    let (id, current) = target(ctx, &user_id).await?;
    let (photo, mime_type) = photos::sent(file).await?;
    let user = User::from(&photos::replace(ctx, Owner::User, &id, current, photo, mime_type).await?);

    ctx.event_param("userId", user.id.clone());
    let extension = ctx.account_model(&user).await?;
    let render = ctx.render();
    Ok(ctx.ok(&AccountModel { user: &user, render, impersonator_user_id: None, extension: &extension }))
}
