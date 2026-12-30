//! Name.com Core API.
use super::*;
use Operation::{Read, Renew, Resend, Transfer, Update};
use php_std::encoding::{base64_encode, rawurlencode};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;

// NameCom.php AVAILABILITY_CACHE_TTL, in seconds.
const AVAILABILITY_TTL: i64 = 60;

// NameCom.php REGISTRANT_COUNTRIES. Name.com takes an order for any other registrant, then never
// submits the transfer to the registry.
const EU_COUNTRIES: &[&str] = &[
    "AT", "AX", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GF", "GP", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MQ", "MT", "NL", "NO", "PL", "PT", "RE", "RO", "SE", "SI", "SK",
];

/// Name.com registrar using the Core v1 endpoints.
pub struct NameCom {
    http: Http,
    authorization: String,
    /// Delegation used when a purchase omits nameservers.
    pub default_nameservers: Vec<String>,
    /// Optional provider-specific cache.
    pub cache: Cache,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Lookup {
    results: Vec<Availability>,
    error: Value,
    message: Value,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Availability {
    domain_name: Option<String>,
    purchasable: Option<bool>,
    purchase_price: Value,
    renewal_price: Value,
    purchase_type: Value,
    premium: Value,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}
fn identifier(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Number(n) if n.is_i64() || n.is_u64() => Some(n.to_string()),
        _ => None,
    }
}
fn date(v: &Value) -> Result<Option<OffsetDateTime>> {
    v.as_str()
        .map(|s| OffsetDateTime::parse(s, &Rfc3339).map_err(|_| Kind::Domain.error(0, "Invalid date")))
        .transpose()
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
}
fn premium(v: &Value) -> bool {
    v["premium"] == true || !matches!(v["purchaseType"].as_str(), None | Some("" | "registration"))
}
fn contact(c: &Contact) -> Value {
    json!({"firstName":c.firstname,"lastName":c.lastname,"companyName":c.org,"email":c.email,"phone":c.phone,
    "address1":c.address1,"address2":c.address2,"city":c.city,"state":c.state,"zip":c.postalcode,"country":c.country})
}

// PHP's json_encode escapes slashes and non-ASCII characters, including surrogate pairs.
fn encode(v: &impl Serialize) -> Result<Bytes> {
    use php_std::json::{self, Flags};
    json::to_vec(v, Flags::NONE)
        .map(Bytes::from)
        .map_err(|_| Kind::Domain.error(0, "Failed to encode request data to JSON"))
}

// Never include arbitrary server text: validation messages can echo contact fields.
fn refusal(op: Operation, path: &str, code: u16, message: &str) -> Error {
    let m = message.to_ascii_lowercase();
    let pricing = path.contains(":getPricing");
    let (kind, reason) = if code == 429 || m.contains("rate limit exceeded") {
        return Kind::RateLimit.error(429, "Rate limit exceeded");
    } else if matches!(op, Operation::Purchase | Transfer) && code == 401 && m.contains("unauthorized") {
        (Kind::Auth, "Unauthorized")
    } else if matches!(op, Operation::Purchase | Transfer) && m.contains("domain is not available") {
        (Kind::DomainTaken, "Domain is not available")
    } else if matches!(op, Transfer)
        && m.contains("we were unable to get authoritative domain information from the registry")
    {
        (Kind::InvalidAuthCode, "Invalid auth code")
    } else if matches!(op, Transfer) && code == 404 && m.contains("the requested domain does not exist.") {
        (Kind::DomainNotTransferable, "The requested domain does not exist.")
    } else if matches!(op, Operation::Purchase | Transfer)
        && m.contains("invalid value for")
        && !m.contains("invalid value for years")
    {
        (Kind::InvalidContact, "Invalid value for contact")
    } else if (matches!(op, Operation::Purchase | Transfer) || pricing) && code == 422 && m.contains("unsupported tld")
        || pricing && m.contains("tld not supported")
        || matches!(op, Operation::Purchase | Transfer) && code == 400 && m.contains("do not support transfers for")
    {
        (Kind::UnsupportedTld, "Unsupported TLD")
    } else if pricing && code == 400 && m.contains("invalid value for years") {
        (Kind::InvalidPeriod, "Invalid value for years")
    } else if pricing && (code == 404 && m.contains("not found") || m.contains("invalid domain name")) {
        (Kind::PriceNotFound, "Price not found")
    } else if path.starts_with("transfers/") && code == 404 {
        (Kind::DomainNotFound, "Domain not found")
    } else if m.contains("none of the submitted domains are valid") {
        (Kind::Domain, "None of the submitted domains are valid")
    } else {
        (Kind::Domain, "Name.com refused the request")
    };
    kind.error(code, reason)
}

#[derive(Default, Serialize, Deserialize)]
struct Prices {
    new: Option<f64>,
    renewal: Option<f64>,
    transfer: Option<f64>,
    premium: bool,
    // Availability only primes some entries. A pricing response is definitive.
    complete: bool,
}
impl Prices {
    fn get(&self, kind: Registration) -> Option<Price> {
        let price = match kind {
            Registration::New => self.new,
            Registration::Renewal => self.renewal,
            Registration::Transfer => self.transfer,
            Registration::Trade => None,
        }?;
        Some(Price { price, premium: self.premium })
    }
    fn apply(&mut self, v: &Value) {
        self.premium = premium(v);
        self.new = number(&v["purchasePrice"]).or(self.new);
        self.renewal = number(&v["renewalPrice"]).filter(|p| *p != 0.).or(self.renewal);
    }
}
impl NameCom {
    /// Authenticate with a username and token.
    pub fn new(username: &str, token: &str) -> Self {
        Self {
            http: Http::new("https://api.name.com"),
            authorization: format!("Basic {}", base64_encode(format!("{username}:{token}").as_bytes())),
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
    /// Override the total deadline.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.http.timeout = timeout;
        self
    }

    async fn send(&self, op: Operation, path: &str, data: Option<Value>) -> Result<Value> {
        let method = match op {
            Update => "PATCH",
            _ if data.is_some() => "POST",
            _ => "GET",
        };
        let body = data.as_ref().map(encode).transpose()?.unwrap_or_default();
        let response = self.request(op, method, path, body).await?;
        let code = response.status().as_u16();
        let v: Value = serde_json::from_slice(response.body())
            .map_err(|_| op.unclear(0, "Failed to parse response from Name.com: Invalid JSON"))?;
        if !v.is_object() || !v["error"].is_null() || !v["message"].is_null() {
            return Err(op.unclear(code, "Unexpected Name.com response"));
        }
        Ok(v)
    }

    /// Whether availability primed a usable purchase price for this term.
    /// Use a fresh cache for each batch and check before calling `get_price`.
    /// This read never makes a pricing request, even on a miss.
    pub async fn has_purchase_quote(&self, domain: &str, years: u32) -> Result<bool> {
        let Some(prices) = self.cache.load_with_term::<Prices>(domain, Some(years), AVAILABILITY_TTL).await? else {
            return Ok(false);
        };
        Ok(!prices.complete && prices.new.is_some_and(|price| price.is_finite() && price > 0.0))
    }

    async fn request(&self, op: Operation, method: &str, path: &str, body: Bytes) -> Result<Response<Bytes>> {
        let req = Request::builder()
            .method(method)
            .uri(format!("{}/core/v1/{path}", self.http.endpoint))
            .header("Content-Type", "application/json")
            .header("Authorization", &self.authorization)
            .body(body)
            .map_err(|_| Kind::Domain.error(0, "Invalid Name.com request"))?;
        let response = self.http.send(op, req).await?;
        if response.status().is_success() {
            return Ok(response);
        }
        let code = response.status().as_u16();
        let v: Value = serde_json::from_slice(response.body())
            .map_err(|_| op.unclear(0, "Failed to parse response from Name.com: Invalid JSON"))?;
        if !v.is_object() || code >= 500 || code == 408 || code < 200 || (300..400).contains(&code) {
            return Err(op.unclear(code, "Unexpected Name.com response"));
        }
        let message = v["message"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| op.unclear(code, "Missing refusal message"))?;
        Err(refusal(op, path, code, &format!("{}({})", message, v["details"].as_str().unwrap_or_default())))
    }
    async fn remove_signer(&self, op: Operation, domain: &str, signer: &DelegationSigner) -> Result<()> {
        let path = format!("domains/{domain}/dnssec/{}", rawurlencode(signer.digest.as_bytes()));
        self.request(op, "DELETE", &path, Bytes::new()).await?;
        Ok(())
    }
    async fn order(&self, op: Operation, path: &str, mut data: Value, price: Option<f64>) -> Result<(String, Value)> {
        if let Some(price) = price {
            if !price.is_finite() {
                return Err(Kind::Domain.error(0, "Invalid purchase price"));
            }
            data["purchasePrice"] = json!(price);
        }
        let v = self.send(op, path, Some(data)).await?;
        let id =
            identifier(&v["order"]).filter(|s| s != "0" && !s.starts_with('-')).ok_or_else(|| op.missing_order())?;
        Ok((id, v))
    }
    async fn check(&self, names: Vec<&str>) -> Result<Vec<Availability>> {
        #[derive(Serialize)]
        struct Query<'a> {
            #[serde(rename = "domainNames")]
            names: Vec<&'a str>,
        }
        let body = encode(&Query { names })?;
        let response = self.request(Read, "POST", "domains:checkAvailability", body).await?;
        let code = response.status().as_u16();
        let lookup: Lookup = serde_json::from_slice(response.body())
            .map_err(|_| Read.unclear(0, "Failed to parse availability from Name.com"))?;
        if !lookup.error.is_null() || !lookup.message.is_null() {
            return Err(Read.unclear(code, "Unexpected Name.com error"));
        }
        Ok(lookup.results)
    }
    async fn pages(&self, path: &str, key: &str) -> Result<Vec<Value>> {
        let mut rows = vec![];
        let mut page = 1;
        loop {
            let v = self.send(Read, &format!("{path}?perPage=1000&page={page}"), None).await?;
            rows.extend(v[key].as_array().into_iter().flatten().cloned());
            let Some(next) = v["nextPage"].as_u64() else { break };
            if next <= page {
                return Err(Kind::Domain.error(0, "Invalid next page"));
            }
            page = next;
        }
        Ok(rows)
    }
}

#[async_trait]
impl Registrar for NameCom {
    async fn cancel_purchase(&self) -> Result<bool> {
        // Name.com has no pending-order cancellation operation.
        Ok(false)
    }

    fn name(&self) -> &'static str {
        "namecom"
    }
    async fn available(&self, domains: &[String]) -> Result<IndexMap<String, bool>> {
        let mut out: IndexMap<_, _> = domains.iter().cloned().map(|d| (d, false)).collect();
        for start in (0..out.len()).step_by(50) {
            let names = out.get_range(start..(start + 50).min(out.len())).expect("batch in bounds");
            let response = match self.check(names.keys().map(String::as_str).collect()).await {
                Err(Error::Failed { message, .. }) if message == "None of the submitted domains are valid" => continue,
                other => other?,
            };
            for row in response {
                let Some(d) = row.domain_name.as_deref() else { continue };
                let Some(slot) = out.get_mut(d) else { continue };
                *slot = row.purchasable == Some(true);
                if self.cache.0.is_none() {
                    continue;
                }
                let v = json!(row);
                self.cache.save(&format!("{d}_availability"), &v.to_string()).await?;
                if *slot && !v["purchasePrice"].is_null() {
                    let mut prices = Prices::default();
                    prices.apply(&v);
                    let years = if d.ends_with(".ai") { 2 } else { 1 };
                    self.cache.save(&format!("{d}_{years}"), &prices).await?;
                }
            }
        }
        Ok(out)
    }
    async fn purchase(&self, domain: &str, p: Purchase<'_>) -> Result<String> {
        let hosts = if p.nameservers.is_empty() { &self.default_nameservers } else { p.nameservers };
        let contacts = json!({"registrant":contact(p.owner),"admin":contact(p.admin.unwrap_or(p.owner)),
            "tech":contact(p.tech.unwrap_or(p.owner)),"billing":contact(p.billing.unwrap_or(p.owner))});
        let data = json!({"domain":{"domainName":domain,"nameservers":hosts,"contacts":contacts,
            "autorenewEnabled":p.auto_renew,"privacyEnabled":true},"years":p.years});
        Ok(self.order(Operation::Purchase, "domains", data, p.price).await?.0)
    }
    fn validate_registrant(&self, domain: &str, registrant: Option<&Contact>) -> Result<()> {
        let eu = domain.rsplit_once('.').is_some_and(|(_, tld)| tld.eq_ignore_ascii_case("eu"));
        let country = registrant.map_or("", |registrant| registrant.country.as_str());
        if eu && !EU_COUNTRIES.iter().any(|eligible| eligible.eq_ignore_ascii_case(country)) {
            return Err(Kind::InvalidContact.error(400, "A .eu domain needs a registrant in an eligible country"));
        }
        Ok(())
    }
    async fn transfer(
        &self,
        domain: &str,
        auth_code: &str,
        price: Option<f64>,
        registrant: Option<&Contact>,
    ) -> Result<String> {
        self.validate_registrant(domain, registrant)?;
        let mut data = json!({"domainName":domain,"authCode":auth_code,"privacyEnabled":true});
        if let Some(registrant) = registrant {
            let registrant = contact(registrant);
            data["contacts"] =
                json!({"registrant":registrant,"admin":registrant,"tech":registrant,"billing":registrant});
        }
        Ok(self.order(Transfer, "transfers", data, price).await?.0)
    }
    async fn renew(&self, domain: &str, years: u32) -> Result<Renewal> {
        let (id, v) = self.order(Renew, &format!("domains/{domain}:renew"), json!({"years":years}), None).await?;
        let expiry = &v["domain"]["expireDate"];
        if !expiry.is_null() && !expiry.is_string() {
            return Err(Renew.unclear(0, "Invalid expiration date"));
        }
        let expires_at = date(expiry).map_err(|_| Renew.unclear(0, "Invalid expiration date"))?;
        Ok(Renewal { order_id: Some(id), expires_at })
    }
    async fn get_auth_code(&self, domain: &str) -> Result<String> {
        let v = self.send(Read, &format!("domains/{domain}:getAuthCode"), None).await?;
        v["authCode"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| Kind::Domain.error(404, "Auth code not found in response"))
    }
    async fn check_transfer_status(&self, domain: &str) -> Result<TransferStatus> {
        let v = self.send(Read, &format!("transfers/{domain}"), None).await?;
        let status = match v["status"].as_str().unwrap_or_default().to_ascii_lowercase().as_str() {
            "completed" => Status::Completed,
            "canceled" | "canceled_pending_refund" | "rejected" => Status::Cancelled,
            "pending" | "pending_transfer" | "submitting_transfer" => Status::PendingRegistry,
            "pending_insert" => Status::PendingAdmin,
            "pending_new_auth_code" | "pending_unlock" => Status::PendingOwner,
            _ => Status::NotTransferrable,
        };
        Ok(TransferStatus {
            status,
            reason: v["statusDetails"].as_str().map(String::from),
            timestamp: date(&v["created"])?,
        })
    }
    async fn update_nameservers(&self, domain: &str, hosts: &[String]) -> Result<Nameservers> {
        let body = json!({"nameservers":hosts});
        let v = match self.send(Operation::Nameservers, &format!("domains/{domain}:setNameservers"), Some(body)).await {
            Err(Error::Failed { kind: Kind::Domain, code, message }) if code >= 400 => {
                return Ok(super::Nameservers { code: Some(code), text: Some(message), ..Default::default() });
            }
            other => other?,
        };
        let nameservers = strings(&v["nameservers"]);
        if v["nameservers"].as_array().is_none_or(|a| a.len() != nameservers.len()) || nameservers != hosts {
            return Err(Operation::Nameservers.unclear(0, "Unconfirmed nameservers"));
        }
        Ok(super::Nameservers { successful: true, nameservers, ..Default::default() })
    }
    async fn get_delegation_signers(&self, domain: &str) -> Result<Vec<DelegationSigner>> {
        let v = self.send(Read, &format!("domains/{domain}/dnssec"), None).await?;
        let signer = |record: &Value| {
            Some(DelegationSigner::new(
                record["keyTag"].as_u64()?.try_into().ok()?,
                record["algorithm"].as_u64()?.try_into().ok()?,
                record["digestType"].as_u64()?.try_into().ok()?,
                record["digest"].as_str()?,
            ))
        };
        v["dnssec"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|record| signer(record).ok_or_else(|| Kind::Domain.error(0, "Invalid DS record")))
            .collect()
    }
    async fn add_delegation_signer(&self, domain: &str, signer: &DelegationSigner) -> Result<()> {
        let data = json!({"keyTag":signer.key_tag,"algorithm":signer.algorithm,"digestType":signer.digest_type,
            "digest":signer.digest});
        self.send(Operation::AddSigner, &format!("domains/{domain}/dnssec"), Some(data)).await?;
        Ok(())
    }
    async fn remove_delegation_signer(&self, domain: &str, signer: &DelegationSigner) -> Result<()> {
        self.remove_signer(Operation::RemoveSigner, domain, signer).await
    }
    async fn remove_dnssec(&self, domain: &str) -> Result<()> {
        for signer in self.get_delegation_signers(domain).await? {
            self.remove_signer(Operation::Dnssec, domain, &signer).await?;
        }
        Ok(())
    }
    async fn update_domain(&self, domain: &str, d: UpdateDetails) -> Result<bool> {
        d.validate()?;
        let mut data = json!({});
        if let Some(b) = d.auto_renew {
            data["autorenewEnabled"] = json!(b);
        }
        if let Some(b) = d.privacy {
            data["privacyEnabled"] = json!(b);
        }
        let v = self.send(Update, &format!("domains/{domain}"), Some(data)).await?;
        if v["domainName"] != domain
            || d.auto_renew.is_some_and(|b| v["autorenewEnabled"] != b)
            || d.privacy.is_some_and(|b| v["privacyEnabled"] != b)
        {
            return Err(Update.unclear(0, "Missing domain update confirmation"));
        }
        Ok(true)
    }
    async fn get_domain(&self, domain: &str) -> Result<Domain> {
        let v = self.send(Read, &format!("domains/{domain}"), None).await?;
        Ok(Domain {
            domain: domain.into(),
            created_at: date(&v["createDate"])?,
            expires_at: date(&v["expireDate"])?,
            auto_renew: Some(v["autorenewEnabled"] == true),
            privacy: v["privacyEnabled"].as_bool(),
            nameservers: Some(strings(&v["nameservers"])),
        })
    }
    async fn tlds(&self) -> Result<Vec<String>> {
        Ok(self
            .pages("tldpricing", "pricing")
            .await?
            .iter()
            .filter_map(|v| v["tld"].as_str().map(String::from))
            .collect())
    }
    async fn get_unverified_contacts(&self) -> Result<Vec<Verification>> {
        let mut out = vec![];
        for v in self.pages("contacts/unverified", "unverifiedContacts").await? {
            let Some(id) = identifier(&v["verificationId"]) else { continue };
            out.push(Verification {
                id,
                email: v["email"].as_str().unwrap_or_default().into(),
                domains: strings(&v["domains"]),
                verify_by: date(&v["verifyBy"])?,
                created_at: date(&v["createDate"])?,
            });
        }
        Ok(out)
    }
    async fn resend_verification(&self, id: &str) -> Result<bool> {
        let path = format!("contacts/verify/{}:resend", rawurlencode(id.as_bytes()));
        let v = self.send(Resend, &path, Some(json!({}))).await?;
        v["sent"].as_bool().ok_or_else(|| Resend.unclear(0, "Missing verification confirmation"))
    }
    async fn suggest(&self, query: &[String], s: Search<'_>) -> Result<IndexMap<String, Suggestion>> {
        let mut data = json!({"keyword":query.join(" ")});
        if !s.tlds.is_empty() {
            data["tldFilter"] = s.tlds.iter().map(|t| json!(t.trim_start_matches('.'))).collect();
        }
        let limit = s.limit.filter(|n| *n != 0);
        if let Some(n) = limit {
            data["limit"] = json!(n);
        }
        let response = self.send(Read, "domains:search", Some(data)).await?;
        let mut out = IndexMap::new();
        for v in response["results"].as_array().into_iter().flatten() {
            let Some(d) = v["domainName"].as_str().filter(|d| !d.is_empty()) else { continue };
            let price = number(&v["purchasePrice"]);
            let premium = premium(v);
            if price.is_some_and(|p| !s.accepts(p)) || s.premium.is_some_and(|b| b != premium) {
                continue;
            }
            out.insert(
                d.to_owned(),
                Suggestion {
                    available: v["purchasable"] == true,
                    price,
                    premium,
                    renewal_price: number(&v["renewalPrice"]),
                    purchase_type: Some(v["purchaseType"].as_str().unwrap_or("registration").into()),
                },
            );
            if limit == Some(out.len()) {
                break;
            }
        }
        Ok(out)
    }
    async fn get_price(&self, domain: &str, years: u32, kind: Registration, ttl: i64) -> Result<Price> {
        let missing = || Kind::PriceNotFound.error(400, format!("Price not found for domain: {domain}"));
        if let Some(prices) = self.cache.load_with_term::<Prices>(domain, Some(years), ttl).await? {
            if let Some(price) = prices.get(kind) {
                return Ok(price);
            }
            if prices.complete && kind != Registration::Trade {
                return Err(missing());
            }
        }
        let v = self.send(Read, &format!("domains/{domain}:getPricing?years={years}"), None).await?;
        let mut prices = Prices {
            new: number(&v["purchasePrice"]),
            renewal: number(&v["renewalPrice"]),
            transfer: number(&v["transferPrice"]),
            premium: v["premium"] == true,
            complete: true,
        };
        let cached = self.cache.load::<String>(&format!("{domain}_availability"), AVAILABILITY_TTL).await?;
        let mut cacheable = true;
        let availability = match cached.and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
            Some(a) => a,
            None => match self.check(vec![domain]).await {
                Ok(v) => json!(v.first()),
                Err(e @ Error::Failed { kind: Kind::RateLimit, .. }) => return Err(e),
                Err(_) => {
                    cacheable = false;
                    Value::Null
                }
            },
        };
        if availability["purchasable"] == true && premium(&availability) {
            prices.apply(&availability);
        }
        if prices.new.is_none() && prices.renewal.is_none() && prices.transfer.is_none() {
            return Err(missing());
        }
        if cacheable {
            self.cache.save(&format!("{domain}_{years}"), &prices).await?;
        }
        prices.get(kind).ok_or_else(missing)
    }
}
