//! `POST /v1/account/tokens/qr`: `Modules/Account/Http/Account/Tokens/QR/Create.php`.

use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::unique_id;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result, params, template};

use crate::http::inputs::{RedirectUrl, Switch};
use crate::{GROUPS_AUTH, SESSIONS_WRITE};

params! { Params {
    url: param!("url", RedirectUrl(false), "URL the QR code opens on the signed-in device. The token ID is added to it as the `tokenId` query parameter. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    phrase: param!("phrase", Switch, "Toggle for security phrase. If enabled, a randomly generated phrase is included in the response and shown to the user who approves the sign-in. Confirming phrases match increases the security of your authentication flow."),
} }

/// Seconds a QR token can be decided and exchanged in (`TOKEN_EXPIRATION_QR`).
const DURATION: i64 = 300;
/// `TOKEN_LENGTH_QR`.
const SECRET_LENGTH: i64 = 64;
/// The longest URL a QR code of a size to scan from a screen holds.
const URL_LENGTH: usize = 512;
/// What the challenge has room for of a user agent, which anyone can send at any length.
const USER_AGENT_LENGTH: usize = 1024;

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 60, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/qr",
    name: "createQRToken",
    sdk: "createQRToken",
    scopes: SESSIONS_WRITE,
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Qr), ..Labels::NONE },
    dry_run: true,
    summary: "Create QR token",
    description: "Start signing in on this device by approving the sign-in from another device where the user is already signed in. Show the returned `url` as a QR code, for example with the [QR code avatar](/docs/references/cloud/client-web/avatars#getQR), and keep the returned `secret` on this device. The signed-in device scans the code, reads the request with [Get QR token](/docs/references/cloud/client-web/account#getQRToken) and approves or rejects it with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). Meanwhile, poll [Get QR token status](/docs/references/cloud/client-web/account#getQRTokenStatus) with the token ID and secret, or subscribe to the `qrTokens.{tokenId}` [Realtime](/docs/apis/realtime) channel. Once the status is `approved`, exchange the token ID and secret for a session with [Create session](/docs/references/cloud/client-web/account#createSession). The token expires after 5 minutes.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "qrToken")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let token_id = unique_id();
    let invalid = |message: String| {
        Error::with_message(ErrorType::GeneralArgumentInvalid, format!("Invalid `url` param: {message}"))
    };
    let link = template::with_url_query(&params.url, &[("tokenId", &token_id)])
        .ok_or_else(|| invalid("URL must have a host or a path after its scheme.".to_owned()))?;
    // A form-encoded body can hold bytes that are no text. The request reader put this character
    // in their place.
    if link.contains(char::REPLACEMENT_CHARACTER) {
        return Err(invalid("URL must be valid UTF-8.".to_owned()));
    }
    if link.len() > URL_LENGTH {
        return Err(invalid(format!("URL with the token ID added must be at most {URL_LENGTH} chars long.")));
    }
    let secret = proofs::token(SECRET_LENGTH)?;
    // `mb_scrub()` writes a question mark for bytes that are no text.
    let mut user_agent = context.user_agent("UNKNOWN").replace(char::REPLACEMENT_CHARACTER, "?");
    user_agent.truncate(user_agent.floor_char_boundary(USER_AGENT_LENGTH));

    // Nobody owns the challenge until it is approved, so it has no permissions. The device asking
    // to be signed in is stored with it, for the user to recognise before deciding.
    let mut row = Document::default();
    row.put("$id", Value::from(token_id.as_str()));
    row.put("type", Value::from("qr"));
    row.put("token", Value::from(proofs::token_hash(&secret)?.as_str()));
    row.put("expire", Timestamp::now().add_seconds(DURATION).into());
    row.put(
        "qr",
        Value::from_json(&json!({
            "status": "pending",
            "phrase": if params.phrase { proofs::phrase() } else { String::new() },
            "url": link,
            "mfa": false,
            "userAgent": user_agent,
            "ip": context.client_ip(),
            "countryCode": context.client_country().await,
        })),
    );
    let db = context.db()?;
    context.commit();
    let token = db.authorization().skip(db.create_document("challenges", row)).await?;
    Ok(context.created(&super::output(context, &token, &secret)))
}
