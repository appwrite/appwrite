//! What the passkey routes share: the project's ceremony, the challenges a ceremony runs on
//! (`Appwrite\Auth\Passkey\Challenges`) and the passkeys a verification may complete.

use php_std::json::{self, Flags};
use serde_json::{Value as Json, json};
use utopia_auth::passkeys::{Ceremony, Challenge, TIMEOUT};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Attributes, User};
use appwrite_core::platform::ActionContext;
use appwrite_core::response::PasskeyChallengeModel;
use appwrite_core::{Error, ErrorType, Result};

/// `Ceremony::TYPE_REGISTRATION`.
pub(crate) const REGISTRATION: &str = "passkeyRegistration";
/// `Ceremony::TYPE_AUTHENTICATION`.
pub(crate) const AUTHENTICATION: &str = "passkeyAuthentication";
/// `APP_LIMIT_USER_PASSKEYS`.
pub(crate) const USER_PASSKEYS: usize = 10;
/// `PASSKEY_TOKEN_DURATION`.
pub(crate) const TOKEN_DURATION: i64 = 60;

/// `Challenges::VERSION`.
const VERSION: i64 = 1;

/// The ceremonies the request may run in its project, `None` without a relying party.
pub(crate) fn ceremony(context: &ActionContext<'_>) -> Option<Ceremony> {
    appwrite_core::auth::passkeys::ceremony(context.project(), &context.origin(""))
}

/// The ceremonies the request may start.
pub(crate) fn start(context: &ActionContext<'_>) -> Result<Ceremony> {
    ceremony(context).ok_or_else(|| {
        Error::with_message(
            ErrorType::UserAuthMethodUnsupported,
            "Passkeys are not configured for this project. Set a relying party ID in the passkey policy and add your app's domain as a web platform.",
        )
    })
}

/// A JSON object as the array PHP decodes it to, empty for anything else.
pub(crate) fn array(value: &Json) -> php_std::Array {
    match json::decode(value.to_string().as_bytes(), Some(true), json::DEFAULT_DEPTH, Flags::THROW_ON_ERROR) {
        Ok(php_std::Value::Array(array)) => array,
        _ => php_std::Array::new(),
    }
}

/// A ceremony's failure: a passkey that cannot be verified is the caller's, the rest is not.
pub(crate) fn failed(error: utopia_auth::Error) -> Error {
    match error {
        utopia_auth::Error::Passkey(_) => Error::new(ErrorType::UserPasskeyInvalid),
        error => Error::internal(error.to_string()),
    }
}

/// `Challenges::issue()`: stores the challenge `id` with what its verification must match.
pub(crate) async fn issue(
    context: &mut ActionContext<'_>,
    id: &str,
    kind: &str,
    ceremony: &Ceremony,
    challenge: &Challenge,
    user: Option<&User>,
    binding: Json,
) -> Result<Document> {
    let mut row = Document::default();
    row.put("$id", Value::from(id));
    row.put("userId", user.map_or(Value::Null, |user| Value::from(user.id.as_str())));
    row.put("userInternalId", user.map_or(Value::Null, |user| documents::internal_id(&user.sequence)));
    row.put("type", Value::from(kind));
    row.put("expire", Timestamp::now().add_seconds(TIMEOUT).into());
    row.put(
        "passkey",
        Value::from_json(&json!({
            "version": VERSION,
            "relyingParty": ceremony.relying_party.fingerprint(),
            "binding": binding,
            "state": challenge.state,
        })),
    );
    let db = context.db()?;
    Ok(db.authorization().skip(db.create_document("challenges", row)).await?)
}

/// `Challenges::consume()`: the ceremony state of the challenge `id`, which is spent. It must be
/// of `kind`, unexpired, issued to `user` for `binding`, under the project's current configuration.
pub(crate) async fn consume(
    context: &mut ActionContext<'_>,
    id: &str,
    kind: &str,
    ceremony: &Ceremony,
    user: Option<&User>,
    binding: Json,
) -> Result<String> {
    let invalid = || Error::new(ErrorType::UserInvalidToken);
    let db = context.db()?;
    let unchecked = db.authorization();
    let challenge = unchecked.skip(db.get_document("challenges", id, Vec::new(), false)).await?;
    let passkey = challenge.json("passkey").unwrap_or_default();
    if challenge.is_empty()
        || challenge.string("type").as_deref() != Some(kind)
        || match user {
            Some(user) => challenge.string("userInternalId").as_deref() != Some(user.sequence.as_str()),
            None => !matches!(challenge.get("userInternalId"), None | Some(Value::Null)),
        }
        || challenge.datetime("expire").is_none_or(|expire| expire < Timestamp::now())
        || passkey.get("version").and_then(Json::as_i64) != Some(VERSION)
        // Compared as text: PHP's `===` also compares the order of the entries.
        || passkey.get("binding").map(Json::to_string) != Some(binding.to_string())
        || passkey.get("relyingParty").and_then(Json::as_str) != Some(ceremony.relying_party.fingerprint().as_str())
    {
        return Err(invalid());
    }
    context.commit();
    if !unchecked.skip(db.delete_document("challenges", id)).await? {
        return Err(invalid());
    }
    passkey
        .get("state")
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::internal("The passkey challenge has no state"))
}

/// The started ceremony (`201`, `passkeyChallenge` model).
pub(crate) fn respond(
    context: &ActionContext<'_>,
    stored: &Document,
    passkey_id: &str,
    challenge: Challenge,
) -> Response {
    context.created(&PasskeyChallengeModel {
        id: stored.id(),
        created_at: &stored.datetime("$createdAt"),
        passkey_id,
        expire: &stored.datetime("expire"),
        public_key: &php_std::Value::<php_std::Never>::Array(challenge.options).to_json(),
    })
}

/// Whether `passkey` is a registration of `user` not verified yet.
pub(crate) fn pending(passkey: &Document, user: &User) -> bool {
    registered_by(passkey, user) && passkey.boolean("verified") != Some(true)
}

fn registered_by(passkey: &Document, user: &User) -> bool {
    !passkey.is_empty()
        && passkey.string("type").as_deref() == Some(crate::base::PROVIDER_PASSKEY)
        && passkey.string("userInternalId").as_deref() == Some(user.sequence.as_str())
}

/// `$passkey->getAttribute('data')['challengeId'] ?? ''`.
pub(crate) fn challenge_id(passkey: &Document) -> String {
    let data = passkey.json("data").unwrap_or_default();
    data.get("challengeId").and_then(Json::as_str).unwrap_or_default().to_owned()
}

/// `$passkey->getAttribute('data')['record']`.
pub(crate) fn record(passkey: &Document) -> Json {
    let mut data = passkey.json("data").unwrap_or_default();
    data.get_mut("record").map(Json::take).unwrap_or_default()
}
