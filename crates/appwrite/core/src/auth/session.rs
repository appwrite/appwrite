//! Session documents shared by sign-in and invitation acceptance.
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};

use crate::Result;
use crate::auth::proofs;
use crate::database::documents::{self, Attributes, Device, User, text};
use crate::platform::ActionContext;

/// A new session of `user`, as the sign-in actions build it: where the request comes from
/// (`$geo->get($request->getClientIP())`), the client the `User-Agent` names, the device the
/// browser holds, and `secret`'s hash. Not stored yet.
pub async fn new_session(
    context: &ActionContext<'_>,
    user: &User,
    device: Option<&Device>,
    provider: &str,
    factors: &[&str],
    secret: &str,
    expire: Timestamp,
) -> Result<Document> {
    let user_agent = context.user_agent("UNKNOWN");
    let ip = context.client_ip();
    let record = context.geo().record(&ip).await.unwrap_or_default();
    let string = |value: &Option<String>| text(value.as_deref());
    let mut session = Document::default();
    session.put("$id", Value::from(crate::database::unique_id().as_str()));
    session.put("userId", Value::from(user.id.as_str()));
    session.put("userInternalId", documents::internal_id(&user.sequence));
    session.put("deviceId", Value::from(device.map(|d| d.id.as_str()).unwrap_or("")));
    let device_sequence = device.map(|d| d.document.sequence_text()).unwrap_or_default();
    session.put("deviceInternalId", Value::from(device_sequence.as_str()));
    session.put("provider", Value::from(provider));
    session.put("secret", Value::from(proofs::token_hash(secret)?.as_str()));
    session.put("userAgent", Value::from(user_agent.as_str()));
    session.put("ip", Value::from(ip.as_str()));
    session.put("factors", documents::strings(&factors.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>()));
    // `strtolower($geoRecord->getCountryCode())`: `--` when unknown.
    let country = record.country_code.clone().map(|c| c.to_lowercase()).unwrap_or_else(|| "--".to_owned());
    session.put("countryCode", Value::from(country.as_str()));
    session.put("continentCode", text(record.continent_code.as_deref().map(str::to_uppercase).as_deref()));
    session.put("latitude", record.latitude.map(Value::Float).unwrap_or(Value::Null));
    session.put("longitude", record.longitude.map(Value::Float).unwrap_or(Value::Null));
    session.put("timeZone", string(&record.time_zone));
    session.put("weatherCode", string(&record.weather_code));
    session.put("postalCode", string(&record.postal_code));
    session.put("autonomousSystemNumber", string(&record.autonomous_system_number));
    session.put("autonomousSystemOrganization", string(&record.autonomous_system_organization));
    session.put("connectionType", string(&record.connection_type));
    session.put("connectionUsageType", string(&record.connection_usage_type));
    session.put("connectionOrganization", string(&record.connection_organization));
    session.put("isp", string(&record.isp));
    session.put("expire", expire.into());
    put_client(&mut session, &user_agent);
    Ok(session)
}

/// The operating system, client and device `user_agent` names
/// (`Detector::getOS()`, `getClient()` and `getDevice()`).
pub fn put_client(document: &mut Document, user_agent: &str) {
    let detected = crate::detector::detect(user_agent);
    document.put("osCode", Value::from(detected.os_code.as_str()));
    document.put("osName", Value::from(detected.os_name.as_str()));
    document.put("osVersion", Value::from(detected.os_version.as_str()));
    document.put("clientType", Value::from(detected.client_type.as_str()));
    document.put("clientCode", Value::from(detected.client_code.as_str()));
    document.put("clientName", Value::from(detected.client_name.as_str()));
    document.put("clientVersion", Value::from(detected.client_version.as_str()));
    document.put("clientEngine", Value::from(detected.client_engine.as_str()));
    document.put("clientEngineVersion", Value::from(detected.client_engine_version.as_str()));
    document.put("deviceName", text(detected.device_name.as_deref()));
    document.put("deviceBrand", text(detected.device_brand.as_deref()));
    document.put("deviceModel", text(detected.device_model.as_deref()));
}
