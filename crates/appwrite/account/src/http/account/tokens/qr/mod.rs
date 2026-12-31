use serde_json::{Value as Json, json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document};

use appwrite_core::database::documents::Attributes;
use appwrite_core::detector::detect;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::dt;

pub mod create;
pub mod get;
pub mod status;

// Pending challenges have no owner. Every caller uses the selected project and accepts only QR challenges.
async fn challenge(db: &Database, token_id: &str, lock: bool) -> utopia_database::Result<Document> {
    let token = db.authorization().skip(db.get_document("challenges", token_id, Vec::new(), lock)).await?;
    Ok(if token.string("type").as_deref() == Some("qr") { token } else { Document::empty() })
}

// Only the creation answer carries a secret. Never serialize the challenge itself.
fn output(context: &ActionContext<'_>, token: &Document, secret: &str) -> Json {
    let qr = token.json("qr").unwrap_or_default();
    let field = |key: &str| qr.get(key).and_then(|value| value.as_str()).unwrap_or_default();
    let expire = token.datetime("expire");
    let device = detect(field("userAgent"));
    let country = field("countryCode");
    json!({
        "$id": token.id(),
        "$createdAt": dt(&token.datetime("$createdAt")),
        "secret": secret,
        "url": field("url"),
        "phrase": field("phrase"),
        "status": status(&qr, expire),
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
    })
}

// Expiry changes only the displayed status of an undecided challenge.
fn status(qr: &serde_json::Value, expire: Option<Timestamp>) -> &str {
    match qr.get("status").and_then(|value| value.as_str()).unwrap_or("pending") {
        "pending" if expire.is_some_and(|at| at < Timestamp::now()) => "expired",
        status => status,
    }
}
