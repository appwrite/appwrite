//! `PUT /v1/users/:userId/labels`: `Modules/Users/Http/Users/Labels/Update.php`.

use php_std::value as php;
use utopia_http::Response;
use utopia_validators::object::{ArrayList, Text};

use appwrite_core::Result;
use appwrite_core::database::documents::{self};
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::http::users::update_one;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PUT "/v1/users/:userId/labels",
    name: "updateUserLabels",
    sdk: "updateLabels",
    scopes: WRITE,
    event: "users.[userId].update.labels",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PUT /v1/users/:userId/labels`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let mut allow: Vec<&'static str> = Vec::with_capacity(62);
    allow.extend(Text::NUMBERS);
    allow.extend(Text::ALPHABET_UPPER);
    allow.extend(Text::ALPHABET_LOWER);
    let validator = ArrayList::new(Text::new(36).with_allow_list(allow), 1000);
    let value = context.required("labels", &validator)?;
    let mut labels: Vec<String> = Vec::new();
    for v in php::array_values(&value) {
        let s = php::to_string(v).unwrap_or_default();
        if !labels.contains(&s) {
            labels.push(s);
        }
    }
    update_one(context, &user_id, "labels", documents::strings(&labels)).await
}
