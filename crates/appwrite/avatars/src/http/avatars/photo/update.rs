use crate::http::avatars::*;

params! { spec Params {
    param!("file", Field::File, "Binary image file of at most 5MB. Allowed file types are png, jpg, jpeg, and webp."),
    param!("userId", Field::UserId, "User ID whose photo to change. Needs the `users.write` scope. Defaults to the currently authenticated user."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/avatars/photo",
    namespace: "avatars", name: "updatePhoto", sdk: "updatePhoto",
    scopes: &["avatars.write", "users.write"], groups: GROUPS, labels: PHOTO_WRITE,
    summary: "Update photo",
    description: "Update the profile photo of the currently authenticated user, or of the user passed as `userId`. Setting another user's photo needs the `users.write` scope, so only API keys and Console admins can pass `userId`. The uploaded image takes priority over every other photo source, including OAuth2 identity photos, Gravatar, and Libravatar. Updating an already customized photo replaces it. The image must be at most 5MB and is sent in a single request.",
    auth: AUTH, method_type: "upload", content_type: "application/json",
    params: Params, responses: &[(200, "account")],
    serve: Php,
);
