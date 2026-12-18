//! What the routes that sign in share (`Modules/Account/Base.php` and the
//! code its actions repeat): the session a sign-in creates, the cookies it is
//! kept in, the account switching device it joins, the exchange of a token
//! for a session (`createSession`), the session alert mail and the accounts a
//! token creation registers.

use serde_json::{Map, Value as Json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Kind, Permission, Query, Role, Value};
use utopia_http::Response;

use appwrite_core::auth::{self, jwt, proofs};
use appwrite_core::database::documents::{self, Attributes, Device, Session, Target, User, text};
use appwrite_core::mail::{self, Mail};
use appwrite_core::platform::ActionContext;
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

/// `SESSION_PROVIDER_EMAIL`.
pub(crate) const PROVIDER_EMAIL: &str = "email";
/// `SESSION_PROVIDER_ANONYMOUS`.
pub(crate) const PROVIDER_ANONYMOUS: &str = "anonymous";
/// `SESSION_PROVIDER_MAGIC_URL`.
pub(crate) const PROVIDER_MAGIC_URL: &str = "magic-url";
/// `SESSION_PROVIDER_PHONE`.
pub(crate) const PROVIDER_PHONE: &str = "phone";
/// `SESSION_PROVIDER_TOKEN`.
pub(crate) const PROVIDER_TOKEN: &str = "token";
/// `SESSION_PROVIDER_PASSKEY`.
pub(crate) const PROVIDER_PASSKEY: &str = "passkey";
/// `SESSION_PROVIDER_QR`.
pub(crate) const PROVIDER_QR: &str = "qr";

/// `$project->getAttribute('auths', [])['duration'] ?? TOKEN_EXPIRATION_LOGIN_LONG`.
pub(crate) fn max_duration(context: &ActionContext<'_>) -> i64 {
    context.project().auth_int("duration", proofs::TOKEN_EXPIRATION_LOGIN_LONG)
}

/// `Role::user($id)` as a role string.
pub(crate) fn user_role(id: &str) -> String {
    Role::user(id, "").to_string()
}

/// `read`, `update` and `delete` for `Role::user($id)`.
pub(crate) fn owner_permissions(id: &str) -> Value {
    appwrite_core::database::users::owner_permissions(id)
}

/// A new session of `user`, as the sign-in actions build it: where the request comes from
/// (`$geo->get($request->getClientIP())`), the client the `User-Agent` names, the device the
/// browser holds, and `secret`'s hash. Not stored yet.
pub(crate) async fn new_session(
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
    let detected = appwrite_core::detector::detect(&user_agent);
    let string = |value: &Option<String>| text(value.as_deref());
    let mut session = Document::default();
    session.put("$id", Value::from(appwrite_core::database::unique_id().as_str()));
    session.put("userId", Value::from(user.id.as_str()));
    session.put("userInternalId", documents::internal_id(user.sequence));
    session.put("deviceId", Value::from(device.map(|d| d.id.as_str()).unwrap_or("")));
    let device_sequence = device.map(|d| d.document.sequence_i64().to_string()).unwrap_or_default();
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
    session.put("osCode", Value::from(detected.os_code.as_str()));
    session.put("osName", Value::from(detected.os_name.as_str()));
    session.put("osVersion", Value::from(detected.os_version.as_str()));
    session.put("clientType", Value::from(detected.client_type.as_str()));
    session.put("clientCode", Value::from(detected.client_code.as_str()));
    session.put("clientName", Value::from(detected.client_name.as_str()));
    session.put("clientVersion", Value::from(detected.client_version.as_str()));
    session.put("clientEngine", Value::from(detected.client_engine.as_str()));
    session.put("clientEngineVersion", Value::from(detected.client_engine_version.as_str()));
    session.put("deviceName", text(detected.device_name.as_deref()));
    session.put("deviceBrand", text(detected.device_brand.as_deref()));
    session.put("deviceModel", text(detected.device_model.as_deref()));
    Ok(session)
}

/// A session just stored, and what the response hands the client.
pub(crate) struct Issued {
    /// The account signed into, as the request's `user` resource now holds it.
    pub user: User,
    pub session: Document,
    /// The session's secret, in clear.
    pub secret: String,
    /// When the session cookie expires.
    pub expire: Timestamp,
}

/// The response of a sign-in: the session (`201`), its cookies, and the
/// `X-Fallback-Cookies` header for a client whose origin is not verified. The
/// session joins the browser's account switching device, whose cookie is issued
/// again. The request's event names the session, and its user is the account
/// signed into (PHP's actions set the `user` resource's attributes).
pub(crate) async fn respond(
    context: &mut ActionContext<'_>,
    issued: Issued,
    device: Option<Device>,
) -> Result<Response> {
    let Issued { user, session, secret, expire } = issued;
    let encoded = proofs::session_store(&user.id, &secret)?;
    let typed = Session::from(&session);
    let country_name = context.country_name(typed.country_code.as_deref().unwrap_or(""));
    let user_name = user.name.clone().unwrap_or_default();
    let model = SessionModel {
        session: &typed,
        user_name: &user_name,
        country_name: &country_name,
        current: true,
        secret: Some(&encoded),
        render: context.render(),
        attributes: context.session_attributes(),
    };
    let mut response = context.created(&model);
    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", typed.id.clone());
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);

    context.fallback_session(&mut response, &encoded);
    let key = context.store().key.clone();
    context.set_cookies(&mut response, &key, &encoded, expire.unix());
    if let Some(device) = device {
        let attached = context.attach_device(&device, &session).await?;
        context.refresh_device_cookie(&mut response, &attached);
    }

    context.events().actor = Some(user.message_payload());
    context.set_user(user);
    Ok(response)
}

/// `$user->tokenVerify($type, $secret, $proof)`: the first token of `owner` (its `tokens`
/// sub-query), of `kind` when one is given, that `secret` proves and that has not expired. Every
/// token proof of the sign-in routes is a SHA-256 hash, so the token and code proofs check alike.
pub(crate) fn token_verify_of(owner: &Document, kind: Option<i64>, secret: &str) -> Option<Document> {
    let now = Timestamp::now();
    owner
        .nested("tokens")
        .into_iter()
        .find(|token| {
            let set = |key: &str| token.get(key).is_some_and(|v| !matches!(v, Value::Null));
            set("secret")
                && set("expire")
                && set("type")
                && kind.is_none_or(|kind| token_type(token) == Some(kind))
                && token.string("secret").is_some_and(|hash| auth::token_verify(secret, &hash))
                && token.datetime("expire").is_some_and(|expire| expire >= now)
        })
        .cloned()
}

/// `verifyFiledToken($tokenId, $secret, ...)`: the account behind the token stored under
/// `token_id`, and that token when `secret` proves it. An account is read even for an unknown
/// ID, so a dead ID answers in the time a live one takes.
pub(crate) async fn verify_filed_token(
    context: &mut ActionContext<'_>,
    token_id: &str,
    secret: &str,
    kind: Option<i64>,
) -> Result<(Document, Option<Document>)> {
    let db = context.db()?;
    let unchecked = db.authorization();
    let token = unchecked.skip(db.get_document("tokens", token_id, Vec::new(), false)).await?;
    let owner_id = if token.is_empty() { token_id.to_owned() } else { token.string_or_empty("userId") };
    let owner = unchecked.skip(db.get_document("users", &owner_id, Vec::new(), false)).await?;
    let verified = if owner.is_empty() { None } else { token_verify_of(&owner, kind, secret) };
    Ok(match verified {
        Some(verified) if verified.id() == token.id() => (owner, Some(verified)),
        _ => (owner, None),
    })
}

/// A token's `type`.
fn token_type(token: &Document) -> Option<i64> {
    token.json("type").and_then(|t| t.as_i64())
}

/// `verifyToken()`: the token stored under `token_id`, else a token of the account `token_id`
/// names, for clients that predate tokenId and send the account's ID that magic URL and OAuth2
/// redirects and server-created tokens gave them.
pub(crate) async fn verify_token(
    context: &mut ActionContext<'_>,
    token_id: &str,
    secret: &str,
    kind: Option<i64>,
) -> Result<(Document, Option<Document>)> {
    let filed = verify_filed_token(context, token_id, secret, kind).await?;
    if filed.1.is_some() {
        return Ok(filed);
    }
    let db = context.db()?;
    let account = db.authorization().skip(db.get_document("users", token_id, Vec::new(), false)).await?;
    let verified = if account.is_empty() { None } else { token_verify_of(&account, kind, secret) };
    Ok((account, verified))
}

/// `createSession()`: the token `secret` proves, named by `token_id` (see `verify_token`),
/// exchanged for a session. The token is
/// claimed and the session stored in one transaction, so of concurrent exchanges only one gets
/// a session. Proving an unverified address claims the account: whoever registered it keeps no
/// other way in. A session secret is `secret_length` characters (the route's token proof's).
pub(crate) async fn create_session(
    context: &mut ActionContext<'_>,
    token_id: &str,
    secret: &str,
    secret_length: Option<i64>,
) -> Result<Response> {
    let device = context.auth_device().await?;
    // The OAuth2 token flow hands back a signed token naming the provider and the identity
    // that signed in, around the token's secret (`Base.php:116-131`).
    let mut oauth: Option<(String, Option<String>)> = None;
    let mut secret = secret.to_owned();
    if let Ok(payload) = jwt::decode_accepted(&context.config().signing_keys, &secret, 60, 0) {
        let provider = payload.get("provider").filter(|p| !php_std::value::empty(p));
        let Some(provider) = provider.and_then(php_std::value::to_string) else {
            return Err(Error::new(ErrorType::UserInvalidToken));
        };
        let identity = payload.get("identity").and_then(Json::as_str).map(str::to_owned);
        oauth = Some((provider, identity));
        secret = payload.get("secret").and_then(php_std::value::to_string).unwrap_or_default();
    }
    let secret = secret.as_str();

    let (owner, token) = verify_token(context, token_id, secret, None).await?;
    let Some(token) = token else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let kind = token_type(&token);
    let oauth2 = kind == Some(proofs::TOKEN_TYPE_OAUTH2);
    // OAuth2 tokens must name their provider.
    if oauth2 && oauth.is_none() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    let mut user = User::from(&owner);

    let duration = max_duration(context);
    let session_secret = match secret_length {
        Some(length) => proofs::token(length)?,
        None => proofs::session_secret(),
    };
    let factor = match kind {
        Some(proofs::TOKEN_TYPE_MAGIC_URL | proofs::TOKEN_TYPE_OAUTH2 | proofs::TOKEN_TYPE_EMAIL) => "email",
        Some(proofs::TOKEN_TYPE_PHONE) => "phone",
        Some(proofs::TOKEN_TYPE_GENERIC) => "token",
        Some(proofs::TOKEN_TYPE_PASSKEY) => "passkey",
        Some(proofs::TOKEN_TYPE_QR) => "qr",
        _ => return Err(Error::new(ErrorType::UserInvalidToken)),
    };
    let provider = match (kind, &oauth) {
        (Some(proofs::TOKEN_TYPE_MAGIC_URL), _) => PROVIDER_MAGIC_URL,
        (Some(proofs::TOKEN_TYPE_PHONE), _) => PROVIDER_PHONE,
        (Some(proofs::TOKEN_TYPE_OAUTH2), Some((provider, _))) => provider.as_str(),
        (Some(proofs::TOKEN_TYPE_PASSKEY), _) => PROVIDER_PASSKEY,
        (Some(proofs::TOKEN_TYPE_QR), _) => PROVIDER_QR,
        _ => PROVIDER_TOKEN,
    };
    let expire = Timestamp::now().add_seconds(duration);
    let mut session =
        new_session(context, &user, device.as_ref(), provider, &[factor], &session_secret, expire).await?;
    // The session is the identity's that signed in, and carries its provider's credentials. A
    // token issued before it named one falls back to any identity of the provider.
    if oauth2 && let Some((provider, identity)) = &oauth {
        let mut queries = vec![
            Query::equal("userInternalId", [user.sequence.to_string().as_str()]),
            Query::equal("provider", [provider.as_str()]),
        ];
        if let Some(identity) = identity.as_deref().filter(|i| !i.is_empty()) {
            queries.push(Query::equal("$id", [identity]));
        }
        let db = context.db()?;
        let identity = db.authorization().skip(db.find_one("identities", queries)).await?;
        if identity.is_empty() {
            return Err(Error::new(ErrorType::UserInvalidToken));
        }
        for key in ["providerUid", "providerRefreshToken", "providerAccessToken", "providerAccessTokenExpiry"] {
            session.put(key, identity.get(key).cloned().unwrap_or(Value::Null));
        }
        session.put("factors", documents::strings(&["email".to_owned(), "oauth2".to_owned()]));
    }
    // A user-verified passkey proves possession and a biometric or PIN: both factors.
    if kind == Some(proofs::TOKEN_TYPE_PASSKEY) {
        session.put("factors", documents::strings(&["passkey".to_owned(), "userVerification".to_owned()]));
        session.put("mfaUpdatedAt", Timestamp::now().into());
    }
    // The device that approved holds the second factor already, so the user is not asked for it
    // again. Nothing was verified on this device, so mfaUpdatedAt stays empty and changing MFA
    // settings here still needs a challenge.
    if kind == Some(proofs::TOKEN_TYPE_QR) {
        let db = context.db()?;
        let challenge = db.authorization().skip(db.get_document("challenges", token.id(), Vec::new(), false)).await?;
        let carries_mfa = match challenge.get("qr") {
            Some(Value::Array(qr) | Value::Object(qr)) => matches!(qr.get_str("mfa"), Some(Value::Bool(true))),
            _ => false,
        };
        if challenge.string("type").as_deref() == Some("qr") && carries_mfa {
            session.put("factors", documents::strings(&[factor.to_owned(), "mfa".to_owned()]));
        }
    }
    session.put("$permissions", owner_permissions(&user.id));
    context.authorization().add_role(&user_role(&user.id));

    // Magic URL and email OTP prove the email, a phone OTP proves the phone.
    let verification = match kind {
        Some(proofs::TOKEN_TYPE_MAGIC_URL | proofs::TOKEN_TYPE_EMAIL) => Some("emailVerification"),
        Some(proofs::TOKEN_TYPE_PHONE) => Some("phoneVerification"),
        _ => None,
    };
    let db = context.db()?;
    let console = context.project().is_console();
    let claim = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let session = session.clone();
        let user = user.clone();
        let token_id = token.id().to_owned();
        async move {
            let unchecked = db.authorization();
            let locked = unchecked.skip(db.get_document("users", &user.id, Vec::new(), true)).await?;
            if !unchecked.skip(db.delete_document("tokens", &token_id)).await? {
                return Ok(None);
            }
            // MFA in force is left alone: the address alone must not discard a second factor.
            let guarded = User::from(&locked).minimum_factors() > 1;
            let unverified = verification.is_some_and(|v| !locked.boolean(v).unwrap_or(false));
            let mut claimed = None;
            if unverified && !guarded {
                let proven = if verification == Some("phoneVerification") { "sms" } else { "email" };
                let mut revoked = user.clone();
                unchecked
                    .skip(revoked.revoke_credentials(&db, console, proven))
                    .await
                    .map_err(|e| utopia_database::Error::new(Kind::Exception, e.message.into_owned()))?;
                claimed = Some(revoked);
            }
            let created = db.create_document("sessions", session).await?;
            let verified = match verification {
                Some(attribute) if !guarded => {
                    let mut updates = Document::default();
                    updates.put(attribute, Value::Bool(true));
                    db.update_document("users", &user.id, updates).await?;
                    Some(attribute)
                }
                _ => None,
            };
            Ok(Some((created, claimed, verified)))
        }
    }))
    .await?;
    let Some((session, claimed, verified)) = claim else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    db.purge_cached_document("users", &user.id).await?;

    let claimed = match claimed {
        Some(revoked) => {
            user = revoked;
            true
        }
        None => false,
    };
    match verified {
        Some("emailVerification") => user.email_verification = Some(true),
        Some(_) => user.phone_verification = Some(true),
        None => {}
    }
    if claimed {
        context.mqtt_revoke(&user.id).await;
        // Before the request's own event, which would reach the registrant with the claimant's data.
        context.realtime_sessions_deleted(&user.id).await;
    }
    let typed = Session::from(&session);
    session_alert(context, &user, &typed).await;

    respond(context, Issued { user, session, secret: session_secret, expire }, device).await
}

/// The `SessionCreated` bus event's mail (`Bus/Listeners/Mails.php`): the account's owner is
/// told of a sign-in, when the project sends session alerts and this is not the account's
/// first session, nor one an emailed code or link opened. A failure is logged: the sign-in
/// stands.
pub(crate) async fn session_alert(context: &mut ActionContext<'_>, user: &User, session: &Session) {
    if let Err(error) = send_session_alert(context, user, session).await {
        tracing::warn!(error = %error.message, "session alert failed");
    }
}

async fn send_session_alert(context: &mut ActionContext<'_>, user: &User, session: &Session) -> Result<()> {
    if !context.project().auth("sessionAlerts").is_some_and(php_std::value::truthy) {
        return Ok(());
    }
    let Some(email) = user.email.clone().filter(|e| !e.is_empty() && e != "0") else { return Ok(()) };
    let provider = session.provider.as_deref().unwrap_or("");
    if [PROVIDER_MAGIC_URL, PROVIDER_TOKEN].contains(&provider) && session.factors.iter().any(|f| f == "email") {
        return Ok(());
    }
    let db = context.db()?;
    if db.count("sessions", vec![Query::equal("userId", [user.id.as_str()])], None).await? == 1 {
        return Ok(());
    }
    let Some(base) = mail::base_template(context.project()) else {
        return Err(Error::internal("Invalid template path"));
    };
    let smtp_enabled = mail::smtp(context.project()).is_some();
    // Custom templates require custom SMTP.
    let custom = if smtp_enabled { context.custom_template("email.sessionAlert") } else { Map::new() };
    let branded = base == mail::BRANDED;
    let subject = match custom.get("subject").filter(|s| !s.is_null()) {
        Some(subject) => php_std::value::to_string(subject).unwrap_or_default(),
        None => context.text("emails.sessionAlert.subject", None),
    };
    let preview = context.text("emails.sessionAlert.preview", None);
    let body = match custom.get("message").filter(|m| !php_std::value::empty(m)) {
        Some(message) => php_std::value::to_string(message).unwrap_or_default(),
        None => {
            let mut template = context.template_file("email-session-alert.tpl")?;
            for key in ["hello", "body", "listDevice", "listIpAddress", "listCountry", "footer", "thanks", "signature"]
            {
                template = template.param(
                    &format!("{{{{{key}}}}}"),
                    &context.text(&format!("emails.sessionAlert.{key}"), None),
                    true,
                );
            }
            template.render()
        }
    };
    let truthy = |value: &Option<String>| value.clone().filter(|v| php_std::value::truthy(&Json::String(v.clone())));
    let client =
        truthy(&session.client_name).or_else(|| truthy(&session.user_agent)).unwrap_or_else(|| "UNKNOWN".to_owned());
    let now = Timestamp::now().format();
    let unknown = context.text("locale.country.unknown", None);
    let country = context.text(&format!("countries.{}", session.country_code.as_deref().unwrap_or("")), Some(&unknown));
    let mut variables = Map::new();
    variables.insert("direction".into(), Json::String(context.text("settings.direction", None)));
    variables.insert("date".into(), Json::String(month_day(&now)));
    // PHP's `format('YYYY')`: the year, four times.
    variables.insert("year".into(), Json::String(now[..4].repeat(4)));
    variables.insert("time".into(), Json::String(now[11..19].to_owned()));
    variables.insert("user".into(), Json::String(user.name.clone().unwrap_or_default()));
    variables.insert("project".into(), context.project_name());
    variables.insert("device".into(), Json::String(client));
    variables.insert("ipAddress".into(), session.ip.clone().map(Json::String).unwrap_or(Json::Null));
    variables.insert("country".into(), Json::String(country));
    let platform = context.config().platform.clone();
    if branded {
        mail::branded_variables(&platform, &mut variables);
    }
    let mail = Mail {
        recipient: email,
        name: String::new(),
        subject,
        template: mail::TEMPLATE_SESSION_ALERT,
        body_template: format!(
            "{}/src/Appwrite/Bus/Listeners/../../../../app/config/locale/templates/{base}.tpl",
            context.config().php_root()
        ),
        body,
        preview,
        smtp: context.alert_smtp(&custom),
        variables,
        custom_mail_options: if branded { mail::platform_sender(&platform) } else { Map::new() },
        headers: Map::new(),
    };
    context.enqueue_mail(&mail).await;
    Ok(())
}

/// `format('F j')` of a `Y-m-d H:i:s.v` date: `December 6`.
fn month_day(date: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month: usize = date.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    let day: u32 = date.get(8..10).and_then(|d| d.parse().ok()).unwrap_or(1);
    format!("{} {day}", MONTHS[month.clamp(1, 12) - 1])
}

/// `findOne('users', [Query::equal($attribute, [$value])])`.
pub(crate) async fn user_by(context: &mut ActionContext<'_>, attribute: &str, value: &str) -> Result<Option<Document>> {
    let db = context.db()?;
    let found = db.find_one("users", vec![Query::equal(attribute, [value])]).await?;
    Ok(if found.is_empty() { None } else { Some(found) })
}

/// A new account's document: the fields every route that registers one sets, `$id` and its
/// permissions (anyone reads it, the account updates and deletes it).
pub(crate) fn new_user(id: &str) -> Document {
    let mut user = Document::default();
    user.put("$id", Value::from(id));
    let owner = Role::user(id, "");
    user.put(
        "$permissions",
        utopia_database::value::list(
            [Permission::read(&Role::any()), Permission::update(&owner), Permission::delete(&owner)]
                .map(|p| Value::from(p.as_str())),
        ),
    );
    user
}

/// `$authorization->skip(fn () => $dbForProject->createDocument('users', $user))`, a
/// duplicate ID being `user_already_exists`.
pub(crate) async fn store_user(context: &mut ActionContext<'_>, user: Document) -> Result<Document> {
    let db = context.db()?;
    let skipped = appwrite_core::database::filters::names(appwrite_core::database::filters::USERS_SUBQUERIES);
    let unchecked = db.authorization();
    match unchecked.skip(db.skip_filters(Some(skipped.as_slice()), db.create_document("users", user))).await {
        Ok(created) => Ok(created),
        Err(e) if e.is_a(Kind::Duplicate) => Err(Error::new(ErrorType::UserAlreadyExists)),
        Err(e) => Err(e.into()),
    }
}

/// The messaging target a new account gets for the address it registered with, under
/// authorization skip; a duplicate identifier is kept as it is.
pub(crate) async fn store_target(
    context: &mut ActionContext<'_>,
    user: &Document,
    provider_type: &str,
    identifier: &str,
) -> Result<Option<Target>> {
    let db = context.db()?;
    let typed = User::from(user);
    let target = appwrite_core::database::users::new_target(&typed, provider_type, identifier);
    match db.authorization().skip(db.create_document("targets", target)).await {
        Ok(created) => Ok(Some(Target::from(&created))),
        Err(e) if e.is_a(Kind::Duplicate) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Stores `token` for the account `recipient` under the lock an address change takes, when the
/// account still has `email` (`Tokens/Email/Create.php:228-260`). Otherwise a token of a
/// throwaway account is stored and deleted, so the answer looks and costs the same, and nothing
/// may be sent. Returns the token as stored, and whether it may be delivered.
pub(crate) async fn store_email_token(
    context: &mut ActionContext<'_>,
    recipient: &str,
    email: &str,
    token: Document,
) -> Result<(Document, bool)> {
    let db = context.db()?;
    let unchecked = db.authorization();
    let created = unchecked
        .skip(Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let token = token.clone();
            let recipient = recipient.to_owned();
            let email = email.to_lowercase();
            async move {
                let current = db.get_document("users", &recipient, Vec::new(), true).await?;
                if current.is_empty() || current.string_or_empty("email").to_lowercase() != email {
                    return Ok(None);
                }
                db.create_document("tokens", token).await.map(Some)
            }
        })))
        .await?;
    if let Some(created) = created {
        db.purge_cached_document("users", recipient).await?;
        return Ok((created, true));
    }
    let dummy = appwrite_core::database::unique_id();
    let mut token = token;
    token.put("userId", Value::from(dummy.as_str()));
    token.put("userInternalId", Value::from(appwrite_core::database::unique_id().as_str()));
    token.put("$permissions", owner_permissions(&dummy));
    let token = unchecked.skip(db.create_document("tokens", token)).await?;
    unchecked.skip(db.delete_document("tokens", token.id())).await?;
    Ok((token, false))
}

/// A token document of `kind` for the account `recipient`, its secret's hash `hash`.
pub(crate) fn new_token(
    context: &ActionContext<'_>,
    recipient: &Document,
    kind: i64,
    hash: &str,
    expire: Value,
) -> Document {
    let internal = documents::internal_id(recipient.sequence_i64());
    token_document(context, recipient.id(), internal, kind, hash, expire)
}

/// A token of `kind` for the account `user_id` (internal ID `internal`), its secret's `hash`
/// stored, owned by the account.
pub(crate) fn token_document(
    context: &ActionContext<'_>,
    user_id: &str,
    internal: Value,
    kind: i64,
    hash: &str,
    expire: Value,
) -> Document {
    let mut token = Document::default();
    token.put("$id", Value::from(appwrite_core::database::unique_id().as_str()));
    token.put("userId", Value::from(user_id));
    token.put("userInternalId", internal);
    token.put("type", Value::Int(kind));
    token.put("secret", Value::from(hash));
    token.put("expire", expire);
    token.put("userAgent", Value::from(context.user_agent("UNKNOWN").as_str()));
    token.put("ip", Value::from(context.client_ip().as_str()));
    token.put("$permissions", owner_permissions(user_id));
    token
}

/// Whether the request's API key, if any, lacks `users.write`: the token's secret proves
/// control of the inbox or phone, so only keys that can already mint tokens read it back.
pub(crate) fn hides_token_secret(context: &ActionContext<'_>) -> bool {
    context.has_api_key() && !context.key_has_scope("users.write")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alert_dates_as_php_formats_them() {
        assert_eq!(month_day("2026-12-06 13:45:12.123"), "December 6");
        assert_eq!(month_day("2026-01-31 00:00:00.000"), "January 31");
    }
}
