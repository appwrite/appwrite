//! Openprovider REST API.
use super::*;
use Operation::{Dnssec, Purchase as Buy, Read, Renew, Resend, Transfer, Update};
use php_std::encoding::rawurlencode;
use serde_json::{Value, json};
use std::sync::Mutex;
use time::format_description::well_known::Rfc3339;

const CHECK_BATCH: usize = 50;
const PAGE: usize = 500;

/// Openprovider registrar using the v1 endpoints.
pub struct Openprovider {
    http: Http,
    username: String,
    password: String,
    token: Mutex<Option<String>>,
    /// Delegation used when a purchase omits nameservers, and sent with every transfer because Openprovider requires it.
    pub default_nameservers: Vec<String>,
    /// Optional provider-specific cache.
    pub cache: Cache,
}

struct Entry {
    id: u64,
    value: Value,
}

fn split(domain: &str) -> Result<Value> {
    let parsed = crate::Domain::new(domain).map_err(|_| Kind::Domain.error(400, "Invalid domain name"))?;
    let host = parsed.get();
    let (name, extension) = host
        .strip_suffix(parsed.suffix())
        .and_then(|name| name.strip_suffix('.'))
        .filter(|_| !parsed.suffix().is_empty())
        .map(|name| (name, parsed.suffix()))
        .or_else(|| host.rsplit_once('.'))
        .ok_or_else(|| Kind::Domain.error(400, "Invalid domain name"))?;
    Ok(json!({"name":name,"extension":extension}))
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}
// Openprovider sends an unset date as an empty string or zeros.
fn date(v: &Value) -> Result<Option<OffsetDateTime>> {
    let Some(s) = v.as_str().filter(|s| !s.is_empty() && !s.starts_with("0000")) else { return Ok(None) };
    OffsetDateTime::parse(&format!("{}Z", s.replace(' ', "T")), &Rfc3339)
        .map(Some)
        .map_err(|_| Kind::Domain.error(0, "Invalid date"))
}
fn hosts(names: &[String]) -> Value {
    names.iter().enumerate().map(|(index, name)| json!({"name":name,"seq_nr":index})).collect()
}
fn toggle(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}
// ITU E.164 assigns these one and two digit country codes. Every other code has three digits.
fn calling_code(digits: &str) -> usize {
    match digits.as_bytes() {
        [b'1' | b'7', ..] => 1,
        [b'2', b'0' | b'7', ..]
        | [b'3', b'0'..=b'4' | b'6' | b'9', ..]
        | [b'4', b'0' | b'1' | b'3'..=b'9', ..]
        | [b'5', b'1'..=b'8', ..]
        | [b'6', b'0'..=b'6', ..]
        | [b'8', b'1' | b'2' | b'4' | b'6', ..]
        | [b'9', b'0'..=b'5' | b'8', ..] => 2,
        _ => 3,
    }
}
fn phone(phone: &str) -> Result<Value> {
    let invalid = || Kind::InvalidContact.error(400, "Invalid phone number");
    let digits: String = phone.strip_prefix('+').ok_or_else(invalid)?.chars().filter(char::is_ascii_digit).collect();
    let (country, national) = digits.split_at_checked(calling_code(&digits)).ok_or_else(invalid)?;
    let (area, subscriber) = national.split_at_checked(3).filter(|(_, rest)| !rest.is_empty()).ok_or_else(invalid)?;
    Ok(json!({"country_code":format!("+{country}"),"area_code":area,"subscriber_number":subscriber}))
}

// Never include the server text: validation messages can echo contact fields.
fn refusal(op: Operation, code: u16, http: u16) -> Error {
    let (kind, reason) = match code {
        50 => (Kind::RateLimit, "Rate limit exceeded"),
        196 | 10001..=10004 => (Kind::Auth, "Authentication failed"),
        10005..=10009 => (Kind::Auth, "Openprovider denied API access"),
        310 => (Kind::Domain, "Openprovider credit is not enough"),
        311 | 326 | 346 | 350 | 362 => (Kind::DomainTaken, "Domain is not available"),
        313 | 328 | 369 | 514 | 542 | 547 => (Kind::DomainNotTransferable, "Domain is not transferable"),
        317 | 318 | 352 | 358 => (Kind::InvalidAuthCode, "Invalid auth code"),
        307 | 322 | 802 => (Kind::UnsupportedTld, "Unsupported TLD"),
        315 | 316 | 343 => (Kind::InvalidPeriod, "Invalid period"),
        320 | 353 | 363 | 365 | 500 => (Kind::DomainNotFound, "Domain not found"),
        100..=195 | 330..=337 | 372 | 373 | 506 => (Kind::InvalidContact, "Invalid contact"),
        19010 => (Kind::Domain, "Openprovider WHOIS privacy contract is not signed"),
        // The registry or Openprovider failed while handling the request.
        10 | 11 | 17 | 199 | 299 | 341 => return op.unclear(code, "Openprovider could not complete the request"),
        _ if http >= 500 => return op.unclear(code, "Unexpected Openprovider response"),
        _ => (Kind::Domain, "Openprovider refused the request"),
    };
    kind.error(code, reason)
}

impl Openprovider {
    /// Authenticate with the username and password of a contact that has API access.
    pub fn new(username: &str, password: &str) -> Self {
        Self {
            http: Http::new("https://api.openprovider.eu"),
            username: username.into(),
            password: password.into(),
            token: Mutex::default(),
            default_nameservers: vec![],
            cache: Cache::default(),
        }
    }
    /// Override the HTTPS API origin.
    pub fn with_endpoint(mut self, endpoint: &str) -> Self {
        self.http.endpoint(endpoint);
        self
    }
    /// Supply a single-attempt transport.
    pub fn with_client(mut self, client: impl Adapter + 'static) -> Self {
        self.http.client = Arc::new(client);
        self
    }
    /// Override the deadline of each request.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.http.timeout = timeout;
        self
    }

    async fn request(
        &self,
        op: Operation,
        method: &str,
        path: &str,
        data: Option<&Value>,
        token: Option<&str>,
    ) -> Result<Value> {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("{}/v1/{path}", self.http.endpoint))
            .header("Content-Type", "application/json");
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let request = request
            .body(data.map(|data| Bytes::from(data.to_string())).unwrap_or_default())
            .map_err(|_| Kind::Domain.error(0, "Invalid Openprovider request"))?;
        let response = self.http.send(op, request).await?;
        let http = response.status().as_u16();
        let mut v: Value = serde_json::from_slice(response.body())
            .map_err(|_| op.unclear(http, "Failed to parse response from Openprovider: Invalid JSON"))?;
        match v["code"].as_u64() {
            Some(0) if response.status().is_success() => Ok(v["data"].take()),
            Some(code) if code != 0 => Err(refusal(op, code.try_into().unwrap_or(u16::MAX), http)),
            _ => Err(op.unclear(http, "Unexpected Openprovider response")),
        }
    }
    async fn login(&self) -> Result<String> {
        let data = json!({"username":self.username,"password":self.password});
        let v = self.request(Read, "POST", "auth/login", Some(&data), None).await?;
        let token = v["token"].as_str().ok_or_else(|| Kind::Auth.error(0, "Missing Openprovider token"))?;
        *self.token.lock().expect("token lock") = Some(token.into());
        Ok(token.into())
    }
    async fn send(&self, op: Operation, method: &str, path: &str, data: Option<Value>) -> Result<Value> {
        let cached = self.token.lock().expect("token lock").clone();
        if let Some(token) = cached {
            match self.request(op, method, path, data.as_ref(), Some(&token)).await {
                // Tokens expire after 48 hours. The refused request was not carried out.
                Err(Error::Failed { kind: Kind::Auth, .. }) => {}
                other => return other,
            }
        }
        let token = self.login().await?;
        self.request(op, method, path, data.as_ref(), Some(&token)).await
    }
    async fn pages(&self, path: &str) -> Result<Vec<Value>> {
        let mut rows = vec![];
        loop {
            let mut v = self.send(Read, "GET", &format!("{path}limit={PAGE}&offset={}", rows.len()), None).await?;
            let Value::Array(page) = v["results"].take() else { break };
            if page.is_empty() {
                break;
            }
            rows.extend(page);
            if v["total"].as_u64().is_none_or(|total| rows.len() as u64 >= total) {
                break;
            }
        }
        Ok(rows)
    }
    // Failed and deleted orders stay listed next to the live one.
    async fn find(&self, domain: &str) -> Result<Entry> {
        let path = format!("domains?full_name={}&", rawurlencode(domain.as_bytes()));
        self.pages(&path)
            .await?
            .into_iter()
            .filter(|v| {
                let (name, extension) = (&v["domain"]["name"], &v["domain"]["extension"]);
                let (Some(name), Some(extension)) = (name.as_str(), extension.as_str()) else { return false };
                format!("{name}.{extension}").eq_ignore_ascii_case(domain)
            })
            .filter_map(|value| Some(Entry { id: value["id"].as_u64()?, value }))
            .max_by_key(|entry| (entry.value["status"] == "ACT", entry.id))
            .ok_or_else(|| Kind::DomainNotFound.error(404, "Domain not found"))
    }
    async fn customer(&self, c: &Contact) -> Result<String> {
        let address = [&c.address1, &c.address2, &c.address3].map(|line| line.trim());
        let street = address.into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join(", ");
        let data = json!({"name":{"first_name":c.firstname,"last_name":c.lastname},"company_name":c.org,
            "email":c.email,"phone":phone(&c.phone)?,"address":{"street":street,"city":c.city,"state":c.state,
            "zipcode":c.postalcode,"country":c.country}});
        // Nothing is ordered yet, so a lost response here leaves no purchase to reconcile.
        let v = self.send(Read, "POST", "customers", Some(data)).await?;
        v["handle"]
            .as_str()
            .filter(|handle| !handle.is_empty())
            .map(String::from)
            .ok_or_else(|| Kind::Domain.error(0, "Missing Openprovider customer handle"))
    }
    async fn customer_or(&self, contact: Option<&Contact>, owner: &str) -> Result<String> {
        match contact {
            Some(contact) => self.customer(contact).await,
            None => Ok(owner.into()),
        }
    }
    async fn private(&self, domain: &Value) -> Result<bool> {
        let extension = domain["extension"].as_str().unwrap_or_default();
        let v = self.send(Read, "GET", &format!("tlds/{}", rawurlencode(extension.as_bytes())), None).await?;
        Ok(v["is_private_whois_allowed"] == true)
    }
    async fn order(&self, op: Operation, path: &str, mut data: Value, price: Option<f64>) -> Result<String> {
        if let Some(price) = price {
            if !price.is_finite() {
                return Err(Kind::Domain.error(0, "Invalid purchase price"));
            }
            data["accept_premium_fee"] = json!(price);
        }
        let v = self.send(op, "POST", path, Some(data)).await?;
        if v["status"] == "FAI" {
            return Err(Kind::Domain.error(0, "Openprovider could not place the order"));
        }
        v["id"].as_u64().filter(|id| *id != 0).map(|id| id.to_string()).ok_or_else(|| op.missing_order())
    }
    async fn change(&self, op: Operation, domain: &str, mut data: Value) -> Result<()> {
        let id = self.find(domain).await?.id;
        data["domain"] = split(domain)?;
        match self.send(op, "PUT", &format!("domains/{id}"), Some(data)).await {
            // The domain already has these settings.
            Err(Error::Failed { code: 1 | 18, .. }) => Ok(()),
            other => other.map(|_| ()),
        }
    }
    async fn check(&self, domains: &[String]) -> Result<Vec<Value>> {
        let domains = domains.iter().map(|domain| split(domain)).collect::<Result<Vec<_>>>()?;
        let data = json!({"domains":domains,"with_price":true});
        let mut v = self.send(Read, "POST", "domains/check", Some(data)).await?;
        match v["results"].take() {
            Value::Array(rows) => Ok(rows),
            _ => Err(Kind::Domain.error(0, "Missing Openprovider availability")),
        }
    }
}

#[async_trait]
impl Registrar for Openprovider {
    fn name(&self) -> &'static str {
        "openprovider"
    }
    async fn available(&self, domains: &[String]) -> Result<IndexMap<String, bool>> {
        let mut out: IndexMap<_, _> = domains.iter().cloned().map(|domain| (domain, false)).collect();
        let names: Vec<_> = out.keys().cloned().collect();
        for batch in names.chunks(CHECK_BATCH) {
            for row in self.check(batch).await? {
                let Some(name) = row["domain"].as_str() else { continue };
                for (_, slot) in out.iter_mut().filter(|(domain, _)| domain.eq_ignore_ascii_case(name)) {
                    *slot = row["status"] == "free";
                }
            }
        }
        Ok(out)
    }
    async fn purchase(&self, domain: &str, p: Purchase<'_>) -> Result<String> {
        let name = split(domain)?;
        let private = self.private(&name).await?;
        let owner = self.customer(p.owner).await?;
        let admin = self.customer_or(p.admin, &owner).await?;
        let tech = self.customer_or(p.tech, &owner).await?;
        let billing = self.customer_or(p.billing, &owner).await?;
        let nameservers = if p.nameservers.is_empty() { &self.default_nameservers } else { p.nameservers };
        let data = json!({"domain":name,"period":p.years,"unit":"y","owner_handle":owner,"admin_handle":admin,
            "tech_handle":tech,"billing_handle":billing,"name_servers":hosts(nameservers),
            "autorenew":toggle(p.auto_renew),"is_private_whois_enabled":private});
        self.order(Buy, "domains", data, p.price).await
    }
    async fn transfer(
        &self,
        domain: &str,
        auth_code: &str,
        price: Option<f64>,
        registrant: Option<&Contact>,
    ) -> Result<String> {
        let name = split(domain)?;
        let private = self.private(&name).await?;
        let mut data = json!({"domain":name,"auth_code":auth_code,"autorenew":"off",
            "import_nameservers_from_registry":true,"name_servers":hosts(&self.default_nameservers),"is_private_whois_enabled":private});
        if let Some(registrant) = registrant {
            let handle = self.customer(registrant).await?;
            for role in ["owner_handle", "admin_handle", "tech_handle", "billing_handle"] {
                data[role] = json!(handle);
            }
        } else {
            data["import_contacts_from_registry"] = json!(true);
        }
        self.order(Transfer, "domains/transfer", data, price).await
    }
    async fn cancel_purchase(&self) -> Result<bool> {
        // Openprovider has no operation that cancels every pending order.
        Ok(false)
    }
    async fn renew(&self, domain: &str, years: u32) -> Result<Renewal> {
        let id = self.find(domain).await?.id;
        let data = json!({"domain":split(domain)?,"id":id,"period":years});
        let v = self.send(Renew, "POST", &format!("domains/{id}/renew"), Some(data)).await?;
        if v["status"] != "ACT" && v["status"] != "REQ" {
            return Err(Renew.unclear(0, "Missing renewal confirmation"));
        }
        // The receipt has no order number and no expiry. The renewal stands even if this read fails.
        let expires_at = self.get_domain(domain).await.ok().and_then(|domain| domain.expires_at);
        Ok(Renewal { order_id: None, expires_at })
    }
    async fn get_auth_code(&self, domain: &str) -> Result<String> {
        let id = self.find(domain).await?.id;
        let v = self.send(Read, "GET", &format!("domains/{id}/authcode"), None).await?;
        v["auth_code"]
            .as_str()
            .filter(|code| !code.is_empty())
            .map(String::from)
            .ok_or_else(|| Kind::Domain.error(404, "Auth code not found in response"))
    }
    async fn check_transfer_status(&self, domain: &str) -> Result<TransferStatus> {
        let v = self.find(domain).await?.value;
        let status = match v["status"].as_str().unwrap_or_default() {
            "ACT" => Status::Completed,
            "REQ" | "SCH" => Status::PendingRegistry,
            "PEN" => Status::PendingAdmin,
            "DEL" => Status::Cancelled,
            _ => Status::NotTransferrable,
        };
        // The order dates are local times sent without an offset.
        Ok(TransferStatus { status, reason: None, timestamp: None })
    }
    async fn update_nameservers(&self, domain: &str, names: &[String]) -> Result<Nameservers> {
        match self.change(Operation::Nameservers, domain, json!({"name_servers":hosts(names)})).await {
            Err(Error::Failed { kind: Kind::Domain, code, message }) if code != 0 => {
                Ok(Nameservers { code: Some(code), text: Some(message), ..Default::default() })
            }
            other => {
                other?;
                Ok(Nameservers { successful: true, nameservers: names.to_vec(), ..Default::default() })
            }
        }
    }
    async fn remove_dnssec(&self, domain: &str) -> Result<()> {
        self.change(Dnssec, domain, json!({"dnssec_keys":[]})).await
    }
    async fn update_domain(&self, domain: &str, d: UpdateDetails) -> Result<bool> {
        d.validate()?;
        let mut data = json!({});
        if let Some(enabled) = d.auto_renew {
            data["autorenew"] = json!(toggle(enabled));
        }
        if let Some(enabled) = d.privacy {
            data["is_private_whois_enabled"] = json!(enabled);
        }
        self.change(Update, domain, data).await?;
        Ok(true)
    }
    async fn get_domain(&self, domain: &str) -> Result<Domain> {
        let v = self.find(domain).await?.value;
        let nameservers = v["name_servers"].as_array().into_iter().flatten();
        Ok(Domain {
            domain: domain.into(),
            created_at: date(&v["creation_date"])?,
            // Openprovider asks for a renewal by this date, which can fall before the registry expiry.
            expires_at: date(&v["renewal_date"])?.or(date(&v["expiration_date"])?),
            auto_renew: match v["autorenew"].as_str() {
                Some("on") => Some(true),
                Some("off") => Some(false),
                _ => None,
            },
            privacy: v["is_private_whois_enabled"].as_bool(),
            nameservers: Some(nameservers.filter_map(|host| host["name"].as_str().map(String::from)).collect()),
        })
    }
    async fn tlds(&self) -> Result<Vec<String>> {
        let rows = self.pages("tlds?status=ACT&").await?;
        Ok(rows.iter().filter_map(|v| v["name"].as_str().map(String::from)).collect())
    }
    async fn get_unverified_contacts(&self) -> Result<Vec<Verification>> {
        // Openprovider verifies an address once for every domain that uses it, one row per domain.
        let mut out: IndexMap<String, Verification> = IndexMap::new();
        for v in self.pages("customers/verifications/emails/domains?").await? {
            let Some(email) = v["email"].as_str().filter(|_| v["status"] != "verified") else { continue };
            let verification = out.entry(email.into()).or_insert_with(|| Verification {
                id: email.into(),
                email: email.into(),
                ..Default::default()
            });
            verification.domains.extend(v["domain"].as_str().map(String::from));
            verification.verify_by = verification.verify_by.or(date(&v["expiration_date"])?);
        }
        Ok(out.into_values().collect())
    }
    async fn resend_verification(&self, id: &str) -> Result<bool> {
        let v = self.send(Resend, "POST", "customers/verifications/emails/restart", Some(json!({"email":id}))).await?;
        v["success"].as_bool().ok_or_else(|| Resend.unclear(0, "Missing verification confirmation"))
    }
    async fn suggest(&self, query: &[String], s: Search<'_>) -> Result<IndexMap<String, Suggestion>> {
        let mut data = json!({"name":query.join(" ")});
        if !s.tlds.is_empty() {
            data["tlds"] = s.tlds.iter().map(|tld| json!(tld.trim_start_matches('.'))).collect();
        }
        let limit = s.limit.filter(|limit| *limit != 0);
        if let Some(limit) = limit {
            data["limit"] = json!(limit);
        }
        let v = self.send(Read, "POST", "domains/suggest-name", Some(data)).await?;
        let rows = v["results"].as_array().into_iter().flatten();
        let names: Vec<_> = rows.filter_map(|row| row["domain"].as_str().map(String::from)).collect();
        let mut out = IndexMap::new();
        for batch in names.chunks(CHECK_BATCH) {
            for row in self.check(batch).await? {
                let Some(domain) = row["domain"].as_str() else { continue };
                let premium = row["is_premium"] == true;
                let price = number(&row["premium"]["price"]["create"])
                    .filter(|_| premium)
                    .or_else(|| number(&row["price"]["reseller"]["price"]));
                if price.is_some_and(|price| !s.accepts(price)) || s.premium.is_some_and(|only| only != premium) {
                    continue;
                }
                let available = row["status"] == "free";
                out.insert(domain.into(), Suggestion { available, price, premium, ..Default::default() });
            }
        }
        out.truncate(limit.unwrap_or(usize::MAX));
        Ok(out)
    }
    async fn get_price(&self, domain: &str, years: u32, kind: Registration, ttl: i64) -> Result<Price> {
        let operation = match kind {
            Registration::New => "create",
            Registration::Transfer => "transfer",
            Registration::Renewal => "renew",
            Registration::Trade => "trade",
        };
        let key = format!("{domain}_{years}_{operation}");
        if let Some(price) = self.cache.load(&key, ttl).await? {
            return Ok(price);
        }
        let name = split(domain)?;
        let part = |field: &str| rawurlencode(name[field].as_str().unwrap_or_default().as_bytes());
        let path = format!(
            "domains/prices?domain.name={}&domain.extension={}&operation={operation}&period={years}",
            part("name"),
            part("extension")
        );
        let v = self.send(Read, "GET", &path, None).await?;
        let price = number(&v["price"]["reseller"]["price"])
            .ok_or_else(|| Kind::PriceNotFound.error(400, format!("Price not found for domain: {domain}")))?;
        let price = Price { price, premium: v["is_premium"] == true };
        self.cache.save(&key, &price).await?;
        Ok(price)
    }
}
