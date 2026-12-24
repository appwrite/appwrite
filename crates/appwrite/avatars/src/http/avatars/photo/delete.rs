use crate::http::avatars::*;

params! { spec Params {
    param!("userId", Field::UserId, "User ID whose photo to change. Needs the `users.write` scope. Defaults to the currently authenticated user."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/avatars/photo",
    namespace: "avatars", name: "deletePhoto", sdk: "deletePhoto",
    scopes: &["avatars.write", "users.write"], groups: GROUPS, labels: PHOTO_WRITE,
    summary: "Delete photo",
    description: "Delete the profile photo of the currently authenticated user, or of the user passed as `userId`, and store the built-in static placeholder in its place. The placeholder is the user's photo from then on, so it takes priority over every other photo source — OAuth2 identity photos, Gravatar, Libravatar, and initials — until a new photo is uploaded with avatars.updatePhoto.",
    auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
