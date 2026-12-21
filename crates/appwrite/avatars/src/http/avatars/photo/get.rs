use crate::http::avatars::*;

params! { spec Params {
    param!("width", Field::Dimension(256), "Output image width in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    param!("height", Field::Dimension(256), "Output image height in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    param!("quality", Field::PhotoQuality, "Output image quality between 0 and 100. Defaults to 100."),
    param!("output", Field::Output, "Output image format. Defaults to 'png'."),
    param!("rating", Field::Rating, "Maximum image rating to fetch from Gravatar/Libravatar. Defaults to 'g'."),
    param!("userId", Field::PhotoUserId, "User ID to resolve the photo for. Pass 'current()' for the currently authenticated user. When omitted, the session user is used only if no emailHash and no name is passed."),
    param!("emailHash", Field::EmailHash, "SHA256 hash of the lowercase, trimmed email address to look up on Gravatar and Libravatar instead of the user's own email. Pass the hash, never the address itself."),
    param!("name", Field::Name, "Name to render initials from instead of the user's own name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/avatars/photo",
    namespace: "avatars", name: "getPhoto", sdk: "getPhoto",
    scopes: &["avatars.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get user photo",
    description: "Returns the best available profile photo for a user. The endpoint tries each source in priority order and returns the first successful result: a custom uploaded photo (see avatars.updatePhoto), OAuth2 identity photo, Gravatar, Libravatar, Appwrite Initials, built-in static fallback.\n\nPassing `userId` — `current()` for the authenticated user — resolves the photo from everything known about that user: identity photos, email, and name. An explicit `emailHash` or `name` then overrides just that value, and the user's remaining sources stay in the chain. Without `userId`, passing `emailHash` and/or `name` resolves the avatar from those values alone: the hash is looked up on Gravatar and Libravatar, the name is rendered as initials, and the session user stays out of the chain so their own photo never shadows the avatar being asked for. When nothing is passed, the photo resolves for the currently authenticated user. Emails are only ever accepted pre-hashed, so no address ends up in a URL.",
    auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
