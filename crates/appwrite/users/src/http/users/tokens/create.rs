//! `POST /v1/users/:userId/tokens`: `Modules/Users/Http/Users/Tokens/Create.php`.

use serde_json::json;
use utopia_database::Document;
use utopia_database::Value as DbValue;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;
use utopia_validators::object::Range;

use appwrite_core::database::documents::{self, Token};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TokenModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, Result};

use crate::base;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/tokens",
    name: "createUserToken",
    sdk: "createToken",
    scopes: WRITE,
    event: "users.[userId].tokens.[tokenId].create",
    audit: audit("tokens.create", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `POST /v1/users/:userId/tokens`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let length = context.optional("length", json!(6), &Range::new(4, 128))?;
    let expire = context.optional("expire", json!(900), &Range::new(60, 31_536_000))?;
    let length = Range::value(&length).unwrap_or(6) as usize;
    let expire = Range::value(&expire).unwrap_or(900);
    let user = base::user_for_change(context, &user_id, &[]).await?;

    let secret = utopia_auth::proofs::Token::new(length as i64).map_err(|e| Error::internal(e.to_string()))?.token();
    let expire_at = Timestamp::now().add_seconds(expire);
    let mut token = Document::default();
    token.put("$id", DbValue::from(appwrite_core::database::unique_id().as_str()));
    token.put("userId", DbValue::from(user.id.as_str()));
    token.put("userInternalId", documents::internal_id(user.sequence));
    // `TOKEN_TYPE_GENERIC`.
    token.put("type", DbValue::Int(8));
    token.put("secret", DbValue::from(base::token_hash(&secret)?.as_str()));
    token.put("expire", expire_at.into());
    token.put("userAgent", DbValue::from(context.user_agent("UNKNOWN").as_str()));
    token.put("ip", DbValue::from(context.client_ip().as_str()));
    let db = context.db()?;
    let token = Token::from(&db.create_document("tokens", token).await?);
    db.purge_cached_document("users", &user.id).await?;
    let model =
        TokenModel { token: &token, secret: Some(&secret), phrase: "", reveal: false, render: context.render() };
    context.event_param("userId", user.id.clone());
    context.event_param("tokenId", token.id.clone());
    context.event_payload_sensitive(&model, &["secret"]);
    Ok(context.created(&model))
}
