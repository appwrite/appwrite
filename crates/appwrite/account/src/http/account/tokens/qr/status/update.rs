//! `PATCH /v1/account/tokens/qr/:tokenId/status`:
//! `Modules/Account/Http/Account/Tokens/QR/Status/Update.php`.

use utopia_database::{Document, Kind, Value};
use utopia_http::Response;

use appwrite_core::auth::{self, proofs};
use appwrite_core::database::documents::{self, Attributes, Token};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::response::TokenModel;
use appwrite_core::{Error, ErrorType, Result, params};

use super::super::{challenge, output, status};
use crate::base::token_document;
use crate::http::inputs::QrTokenStatus;
use crate::{ACCOUNT, GROUPS_AUTH, audit};

params! { Params {
    token_id: param!("tokenId", ProjectUid, "QR token ID, the `tokenId` query parameter of the scanned URL."),
    status: param!("status", QrTokenStatus, "New status of the QR token. Can be one of: approved, rejected."),
} }

const APPROVED: &str = "approved";

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 60, 3600)];

pub const ROUTE: Route = route!(
    PATCH "/v1/account/tokens/qr/:tokenId/status",
    name: "updateQRTokenStatus",
    sdk: "updateQRTokenStatus",
    scopes: ACCOUNT,
    audit: audit("qr.token.update", "user/{user.$id}"),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Qr), ..Labels::NONE },
    dry_run: true,
    summary: "Update QR token status",
    description: "Approve or reject a QR token as the signed-in user. Approving lets the device that created the token sign in as this user: it exchanges the token ID and its secret for a session with [Create session](/docs/references/cloud/client-web/account#createSession). If the user has MFA enabled, they can only approve from a session that completed it, and the new session does not ask for a second factor again. Only a pending token that has not expired can be updated, and the first decision is final. Before approving, show the user the device details from [Get QR token](/docs/references/cloud/client-web/account#getQRToken).",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrToken")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { token_id, status: decision } = params;
    let invalid = || Error::new(ErrorType::UserInvalidToken);
    let user = context.user().cloned().ok_or_else(|| Error::new(ErrorType::UserUnauthorized))?;
    // MFA the approving session passed counts for the new session too. A JWT names a session
    // without proving the caller holds it, so an approval made with one passes nothing on.
    let invalidated_at = context.project().auth("sessionsInvalidatedAt").and_then(|value| value.as_str());
    let factors = user.minimum_factors();
    let mfa = factors > 1
        && auth::session_verify(&user.sessions, &context.store().secret, invalidated_at)
            .is_some_and(|session| session.factors.len() >= factors);
    let internal = documents::internal_id(&user.sequence);
    let template = token_document(context, &user.id, internal, proofs::TOKEN_TYPE_QR, "", Value::Null);

    // Decided under a row lock: of concurrent decisions the first one wins. An approval issues the
    // sign-in token in the same transaction, so a token is never approved without one.
    let db = context.db()?;
    context.commit();
    let decided = Box::pin(db.with_transaction(|| {
        let (db, user, mut issued) = (db.clone(), user.clone(), template.clone());
        let (token_id, decision) = (token_id.clone(), decision.clone());
        async move {
            let current = challenge(&db, &token_id, true).await?;
            let mut qr = current.json("qr").unwrap_or_default();
            if current.is_empty() || status(&qr, current.datetime("expire")) != "pending" {
                return Ok(None);
            }
            qr["status"] = decision.as_str().into();
            let unchecked = db.authorization();
            let mut updates = Document::default();
            let token = if decision == APPROVED {
                // The device that created the QR token already holds the secret, so the sign-in
                // token shares its ID, its hashed secret and its expiry.
                issued.put("$id", Value::from(current.id()));
                issued.put("secret", current.get("token").cloned().unwrap_or(Value::Null));
                issued.put("expire", current.get("expire").cloned().unwrap_or(Value::Null));
                let token = unchecked.skip(db.create_document("tokens", issued)).await?;
                qr["mfa"] = mfa.into();
                updates.put("userId", Value::from(user.id.as_str()));
                updates.put("userInternalId", documents::internal_id(&user.sequence));
                Some(token)
            } else {
                None
            };
            updates.put("qr", Value::from_json(&qr));
            let current = unchecked.skip(db.update_document("challenges", current.id(), updates)).await?;
            Ok(Some((current, token)))
        }
    }))
    .await;
    let (token, issued) = match decided {
        Ok(decided) => decided.filter(|(token, _)| !token.is_empty()).ok_or_else(invalid)?,
        // A sign-in token with this ID exists, so the QR token was approved before.
        Err(error) if error.is_a(Kind::Duplicate) => return Err(invalid()),
        Err(error) => return Err(error.into()),
    };

    if let Some(issued) = issued {
        db.purge_cached_document("users", &user.id).await?;
        let render = context.render();
        context.events().event = Some("users.[userId].tokens.[tokenId].create".to_owned());
        context.event_param("userId", user.id.clone());
        context.event_param("tokenId", issued.id());
        let issued = Token::from(&issued);
        let model = TokenModel { token: &issued, secret: Some(""), phrase: "", reveal: false, render };
        context.event_payload_sensitive(&model, &["secret"]);
    }
    // Once the sign-in token is committed and the user is out of the cache, so the device can act on it.
    context.realtime_qr_token(token.id(), &decision).await;
    Ok(context.ok(&output(context, &token, "")))
}
