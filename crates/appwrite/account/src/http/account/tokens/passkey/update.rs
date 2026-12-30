//! `PUT /v1/account/tokens/passkey`: `Modules/Account/Http/Account/Tokens/Passkey/Update.php`.

use serde_json::{Value as Json, json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Query, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, Token};
use appwrite_core::params;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::response::TokenModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{PROVIDER_PASSKEY, new_token};
use crate::http::inputs::Credential;
use crate::passkeys::{self, TOKEN_DURATION};
use crate::{SESSIONS_WRITE, audit};

params! { Params {
    challenge_id: param!("challengeId", ProjectUid, "Challenge ID returned by createPasskeyToken."),
    credential: param!("credential", Credential, "Authentication credential returned by the authenticator, in the JSON form produced by `PublicKeyCredential.toJSON()`."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    PUT "/v1/account/tokens/passkey",
    name: "updatePasskeyToken",
    sdk: "updatePasskeyToken",
    scopes: SESSIONS_WRITE,
    audit: audit("passkey.token.create", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update passkey token",
    description: "Complete a passkey sign-in started with [Create passkey token](/docs/references/cloud/client-web/account#createPasskeyToken). Pass the challenge ID and the JSON form of the credential returned by `navigator.credentials.get()`, for example `credential.toJSON()`. The returned token includes its secret and expires after 1 minute: exchange it for a session with [Create session](/docs/references/cloud/client-web/account#createSession). Passkeys require user verification, so the session also satisfies MFA. Each challenge can only be used once.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "tokenSecret")],
    serve: Rust(action)
);

/// The members of `PublicKeyCredential.toJSON()`. Guests call this route, so only these reach the
/// ceremony.
const ALLOWED_KEYS: [&str; 6] =
    ["id", "rawId", "type", "response", "authenticatorAttachment", "clientExtensionResults"];

/// `PUT /v1/account/tokens/passkey`: a token of the account whose passkey signed the challenge,
/// with its secret. The challenge is spent whether the credential verifies or not.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let invalid = || Error::new(ErrorType::UserPasskeyInvalid);
    // A changed configuration voids the challenges still open.
    let ceremony = passkeys::ceremony(context).ok_or_else(|| Error::new(ErrorType::UserInvalidToken))?;
    let mut credential = params.credential;
    if let Json::Object(members) = &mut credential {
        members.retain(|name, _| ALLOWED_KEYS.contains(&name.as_str()));
    }
    let credential = passkeys::array(&credential);
    let state =
        passkeys::consume(context, &params.challenge_id, passkeys::AUTHENTICATION, &ceremony, None, json!([])).await?;
    let identifier = ceremony.identify(&credential).map_err(passkeys::failed)?;

    let db = context.db()?;
    let unchecked = db.authorization();
    let queries = vec![
        Query::equal("identifier", [identifier.as_str()]),
        Query::equal("type", [PROVIDER_PASSKEY]),
        Query::equal("verified", [true]),
    ];
    let passkey = unchecked.skip(db.find_one("authenticators", queries)).await?;
    if passkey.is_empty() {
        return Err(invalid());
    }
    // The internal ID guards against a deleted user whose public ID was reused.
    let user = unchecked.skip(db.get_document("users", &passkey.string_or_empty("userId"), Vec::new(), false)).await?;
    if user.is_empty() || Some(user.sequence_text()) != passkey.string("userInternalId") {
        return Err(invalid());
    }

    // Verified against the locked record, so concurrent sign-ins with one credential see each
    // other's counters.
    Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let (ceremony, state, credential) = (&ceremony, &state, &credential);
        let passkey_id = passkey.id().to_owned();
        async move {
            let unchecked = db.authorization();
            let current = unchecked.skip(db.get_document("authenticators", &passkey_id, Vec::new(), true)).await?;
            if current.is_empty() || current.boolean("verified") != Some(true) {
                return Ok(Err(invalid()));
            }
            let mut data = current.json("data").unwrap_or_default();
            let record = passkeys::array(&passkeys::record(&current));
            let verified = match ceremony.verify_authentication(state.as_bytes(), credential, &record) {
                Ok(verified) => verified,
                Err(error) => return Ok(Err(passkeys::failed(error))),
            };
            let algorithm = match verified.algorithm() {
                Ok(algorithm) => algorithm,
                Err(error) => return Ok(Err(passkeys::failed(error))),
            };
            data["record"] = php_std::Value::<php_std::Never>::Array(verified.record).to_json();
            let mut updates = Document::default();
            updates.put("data", Value::from_json(&data));
            updates.put("algorithm", Value::Int(algorithm));
            updates.put("accessedAt", Timestamp::now().into());
            unchecked.skip(db.update_document("authenticators", &passkey_id, updates)).await?;
            Ok(Ok(()))
        }
    }))
    .await??;

    // Only after the verification, so the answer never reveals who owns an unproven credential.
    if user.boolean("status") == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }
    let secret = proofs::session_secret();
    let expire = Timestamp::now().add_seconds(TOKEN_DURATION);
    let token = new_token(context, &user, proofs::TOKEN_TYPE_PASSKEY, &proofs::token_hash(&secret)?, expire.into());
    let token = unchecked.skip(db.create_document("tokens", token)).await?;
    db.purge_cached_document("users", user.id()).await?;

    context.events().audit_resource = Some(format!("user/{}", user.id()));
    Ok(context.created(&TokenModel {
        token: &Token::from(&token),
        secret: Some(&secret),
        phrase: "",
        reveal: true,
        render: context.render(),
    }))
}
