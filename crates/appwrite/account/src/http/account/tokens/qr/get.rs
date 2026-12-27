//! The signed-in scanner reads the device requesting approval.

use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::database::documents::Attributes;
use appwrite_core::detector::detect;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::response::dt;
use appwrite_core::{Error, ErrorType, Result, params};

use crate::{ACCOUNT, GROUPS_AUTH};

params! { Params {
    token_id: param!("tokenId", ProjectUid, "QR token ID, the `tokenId` query parameter of the scanned URL."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 60, 3600)];

pub const ROUTE: Route = route!(
    GET "/v1/account/tokens/qr/:tokenId",
    name: "getQRToken",
    sdk: "getQRToken",
    scopes: ACCOUNT,
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Qr), ..Labels::NONE },
    summary: "Get QR token",
    description: "Get a QR token by its unique ID, as the signed-in user who scanned its QR code. The response describes the device asking to be signed in, its IP, country, browser and operating system, and the security phrase if one was requested. Show these to the user before they approve or reject the sign-in with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). The secret is never included.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrToken")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    // A pending challenge has no owner yet. PHP reads it in the selected project after the
    // account scope and QR authentication checks and accepts only a QR challenge.
    let db = context.db()?;
    let token = db.authorization().skip(db.get_document("challenges", &params.token_id, Vec::new(), false)).await?;
    if token.is_empty() || token.string("type").as_deref() != Some("qr") {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }

    let qr = token.json("qr").unwrap_or_default();
    let field = |key: &str| qr.get(key).and_then(|value| value.as_str()).unwrap_or_default();
    let expire = token.datetime("expire");
    let status = match qr.get("status").and_then(|value| value.as_str()).unwrap_or("pending") {
        "pending" if expire.is_some_and(|at| at < Timestamp::now()) => "expired",
        status => status,
    };
    let device = detect(field("userAgent"));
    let country = field("countryCode");

    // Only the creation response carries a secret. Never serialize the challenge itself.
    Ok(context.ok(&json!({
        "$id": token.id(),
        "$createdAt": dt(&token.datetime("$createdAt")),
        "secret": "",
        "url": field("url"),
        "phrase": field("phrase"),
        "status": status,
        "expire": dt(&expire),
        "ip": field("ip"),
        "osCode": device.os_code,
        "osName": device.os_name,
        "osVersion": device.os_version,
        "clientType": device.client_type,
        "clientCode": device.client_code,
        "clientName": device.client_name,
        "clientVersion": device.client_version,
        "clientEngine": device.client_engine,
        "clientEngineVersion": device.client_engine_version,
        "deviceName": device.device_name.unwrap_or_default(),
        "deviceBrand": device.device_brand.unwrap_or_default(),
        "deviceModel": device.device_model.unwrap_or_default(),
        "countryCode": country,
        "countryName": context.country_name(country),
    })))
}
