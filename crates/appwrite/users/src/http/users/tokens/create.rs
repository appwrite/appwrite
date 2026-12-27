//! `POST /v1/users/:userId/tokens`: `Modules/Users/Http/Users/Tokens/Create.php`.

use utopia_database::Document;
use utopia_database::Value as DbValue;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use crate::http::users::inputs::OptionalRange;
use appwrite_core::database::documents::{self, Token};
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TokenModel;

use appwrite_core::{Error, Result};

use crate::base;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    length: param!("length", OptionalRange(4, 128, 6), "Token length in characters. The default length is 6 characters"),
    expire: param!("expire", OptionalRange(60, 31_536_000, 900), "Token expiration period in seconds. The default expiration is 15 minutes."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/tokens",
    name: "createUserToken",
    sdk: "createToken",
    scopes: WRITE,
    summary: "Create token",
    description: "/docs/references/users/create-token.md",
    group: "sessions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "token")],
    event: "users.[userId].tokens.[tokenId].create",
    audit: audit("tokens.create", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `POST /v1/users/:userId/tokens`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id, length, expire } = params;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[]).await?;

    let secret = utopia_auth::proofs::Token::new(length).map_err(|e| Error::internal(e.to_string()))?.token();
    let expire_at = Timestamp::now().add_seconds(expire);
    let mut token = Document::default();
    token.put("$id", DbValue::from(appwrite_core::database::unique_id().as_str()));
    token.put("userId", DbValue::from(user.id.as_str()));
    token.put("userInternalId", documents::internal_id(&user.sequence));
    // `TOKEN_TYPE_GENERIC`.
    token.put("type", DbValue::Int(8));
    token.put("secret", DbValue::from(base::token_hash(&secret)?.as_str()));
    token.put("expire", expire_at.into());
    token.put("userAgent", DbValue::from(context.user_agent("UNKNOWN").as_str()));
    token.put("ip", DbValue::from(context.client_ip().as_str()));
    context.commit();
    let token = Token::from(&db.create_document("tokens", token).await?);
    db.purge_cached_document("users", &user.id).await?;
    let model =
        TokenModel { token: &token, secret: Some(&secret), phrase: "", reveal: false, render: context.render() };
    context.event_param("userId", user.id.clone());
    context.event_param("tokenId", token.id.clone());
    context.event_payload_sensitive(&model, &["secret"]);
    Ok(context.created(&model))
}
