use utopia_http::Method;

use appwrite_core::platform::{ActionContext, Audit, Reply, Route};
use appwrite_core::{Result, params, route};

use crate::http::avatars::params::UserId;
use crate::http::avatars::photo::target;
use crate::http::avatars::{AUTH, GROUPS, USER_PHOTO};
use crate::photos::{self, Owner};

params! { Params {
    user_id: param!("userId", UserId, "User ID whose photo to change. Needs the `users.write` scope. Defaults to the currently authenticated user."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/avatars/photo",
    namespace: "avatars", name: "deletePhoto", sdk: "deletePhoto",
    scopes: &["avatars.write", "users.write"],
    event: Some("users.[userId].update.avatar"),
    // The action sets the resource: a 204 has no body to read it from.
    audit: Some(Audit { event: "user.update", resource: "" }),
    groups: GROUPS, labels: USER_PHOTO,
    summary: "Delete photo",
    description: "Delete the profile photo of the currently authenticated user, or of the user passed as `userId`, and store the built-in static placeholder in its place. The placeholder is the user's photo from then on, so it takes priority over every other photo source — OAuth2 identity photos, Gravatar, Libravatar, and initials — until a new photo is uploaded with avatars.updatePhoto.",
    auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { user_id } = params;
    let (id, current) = target(ctx, &user_id).await?;
    let photo = photos::placeholder(Owner::User).await?;
    photos::replace(ctx, Owner::User, &id, current, photo, "image/png").await?;

    ctx.events().audit_resource = Some(format!("user/{id}"));
    ctx.event_param("userId", id);
    Ok(ctx.no_content())
}
