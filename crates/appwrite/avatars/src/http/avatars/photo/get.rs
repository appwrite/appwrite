use sha2::{Digest, Sha256};
use utopia_http::Method;

use appwrite_core::avatars::AvatarRange;
use appwrite_core::database::documents::load_user;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::http::avatars::inputs::{CURRENT, EmailHash, Name, PhotoFormat, PhotoUserId, Rating};
use crate::http::avatars::{AUTH, GROUPS, LOCATION_AUTH, PHOTO_CACHE_CONTROL};
use crate::photos::{self, Owner, Rendition};
use crate::remote::remote;
use crate::render;

params! { Params {
    width: param!("width", AvatarRange(256, 0, 2000), "Output image width in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    height: param!("height", AvatarRange(256, 0, 2000), "Output image height in pixels. Pass an integer between 0 and 2000. Defaults to 256."),
    quality: param!("quality", AvatarRange(100, 0, 100), "Output image quality between 0 and 100. Defaults to 100."),
    output: param!("output", PhotoFormat, "Output image format. Defaults to 'png'."),
    rating: param!("rating", Rating, "Maximum image rating to fetch from Gravatar/Libravatar. Defaults to 'g'."),
    user_id: param!("userId", PhotoUserId, "User ID to resolve the photo for. Pass 'current()' for the currently authenticated user. When omitted, the session user is used only if no emailHash and no name is passed.", example: "current()"),
    email_hash: param!("emailHash", EmailHash, "SHA256 hash of the lowercase, trimmed email address to look up on Gravatar and Libravatar instead of the user's own email. Pass the hash, never the address itself."),
    name: param!("name", Name, "Name to render initials from instead of the user's own name. Max length: 128 chars."),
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
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { width, height, quality, output, rating, mut user_id, mut email_hash, mut name } = params;

    // An email hash or a name already says who is asked about, so the caller stands in only when
    // neither is passed.
    if user_id.is_empty() && email_hash.is_empty() && name.is_empty() {
        CURRENT.clone_into(&mut user_id);
    }
    let user = match user_id.as_str() {
        "" => None,
        CURRENT => ctx.roles_user().filter(|user| !user.id.is_empty()).cloned(),
        id => Some(load_user(&ctx.db()?, id).await?.ok_or_else(|| Error::new(ErrorType::UserNotFound))?),
    };

    let rendition = Rendition { width, height, quality, output };
    // Each parameter overrides only its own source, and the user's others stay.
    let mut photo = None;
    if let Some(user) = user {
        if name.is_empty() {
            name = user.name.unwrap_or_default();
        }
        if let Some(email) = user.email.filter(|email| email_hash.is_empty() && !email.is_empty()) {
            let email = email.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).to_ascii_lowercase();
            email_hash = hex::encode(Sha256::digest(email));
        }
        let photo_id = user.photo_id.unwrap_or_default();
        if let Some(photo) = photos::uploaded(ctx, Owner::User, &user.id, &photo_id, rendition).await? {
            return Ok(ctx.image(output.mime_type(), photo, PHOTO_CACHE_CONTROL));
        }
        photo = photos::identity(&ctx.db()?, remote()?, &user.id).await?;
    }
    if photo.is_none() {
        photo = photos::registered(remote()?, &email_hash, width, height, &rating).await;
    }
    let photo = match photo {
        Some(photo) => rendition.render(photo, render::limits(ctx)).await,
        None => rendition.draw(ctx, Owner::User, &name).await?,
    };
    Ok(ctx.image(output.mime_type(), photo, PHOTO_CACHE_CONTROL))
}
