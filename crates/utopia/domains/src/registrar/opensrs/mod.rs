//! OpenSRS XCP registrar.
mod xml;
use super::*;
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;

/// OpenSRS registrar. The default origin is the Horizon endpoint used by PHP.
pub struct OpenSrs {
    http: Http,
    key: String,
    username: String,
    password: String,
    /// Delegation used when a purchase omits nameservers.
    pub default_nameservers: Vec<String>,
    /// Optional provider-specific cache.
    pub cache: Cache,
}

fn contact(c: &Contact) -> Value {
    let owner = c.owner.clone().unwrap_or_else(|| format!("{} {}", c.firstname, c.lastname));
    json!({"first_name":c.firstname,"last_name":c.lastname,"email":c.email,"phone":c.phone,
        "address1":c.address1,"city":c.city,"state":c.state,"postal_code":c.postalcode,
        "country":c.country,"owner":owner,"org_name":c.org})
}
fn date(v: &Value, op: Operation) -> Result<Option<OffsetDateTime>> {
    if v.is_null() {
        return Ok(None);
    }
    let invalid = || op.unclear(0, "Invalid date from OpenSRS");
    let s = v.as_str().ok_or_else(invalid)?;
    let mut stamp = s.trim().replace(' ', "T");
    if stamp.len() == 10 {
        stamp.push_str("T00:00:00");
    }
    if stamp.len() == 19 {
        stamp.push('Z');
    }
    OffsetDateTime::parse(&stamp, &Rfc3339).map(Some).map_err(|_| invalid())
}
fn flag(v: &Value) -> Option<bool> {
    match v.as_str()? {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}
fn receipt(v: &Value, op: Operation) -> Result<String> {
    v.as_str().filter(|s| !s.trim().is_empty() && *s != "0").map(String::from).ok_or_else(|| op.missing_order())
}
fn refused(op: Operation, code: u16, text: &str) -> Error {
    let (kind, reason) = match (op, code) {
        (Operation::Purchase | Operation::Transfer, 485) => (Kind::DomainTaken, "Domain is already in this account"),
        (Operation::Purchase | Operation::Transfer, 465) if text.contains("Invalid data") => {
            (Kind::InvalidContact, "Invalid data")
        }
        (Operation::Purchase, 465) if text.contains("password") => (Kind::Auth, "Invalid password"),
        (Operation::Transfer, 487) => (Kind::DomainNotTransferable, "Domain is not transferable"),
        _ => (Kind::Domain, "OpenSRS refused the request"),
    };
    kind.error(code, reason)
}
impl OpenSrs {
    /// Set reseller credentials.
    pub fn new(key: &str, username: &str, password: &str) -> Self {
        Self {
            http: Http::new("https://horizon.opensrs.net:55443"),
            key: key.into(),
            username: username.into(),
            password: password.into(),
            cache: Cache::default(),
            default_nameservers: vec![],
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

    /// X-Signature for the exact XCP envelope bytes, using OpenSRS's double MD5.
    pub fn signature(xml: &[u8], key: &[u8]) -> [u8; 32] {
        use php_std::string::md5_hex;
        let mut input = Vec::with_capacity(xml.len().max(32) + key.len());
        input.extend_from_slice(xml);
        input.extend_from_slice(key);
        let digest = md5_hex(&input);
        input.clear();
        input.extend_from_slice(&digest);
        input.extend_from_slice(key);
        md5_hex(&input)
    }

    async fn send(&self, op: Operation, action: &str, domain: Option<&str>, attrs: Value) -> Result<Value> {
        let xml = xml::envelope(action, domain, &attrs);
        let signature = Self::signature(xml.as_bytes(), self.key.as_bytes());
        let req = Request::builder()
            .method("POST")
            .uri(self.http.endpoint.as_str())
            .header("Content-Type", "text/xml")
            .header("X-Username", self.username.as_str())
            .header("X-Signature", signature.as_slice())
            .body(Bytes::from(xml))
            .map_err(|_| Kind::Domain.error(0, "Invalid OpenSRS request"))?;
        let response = self.http.send(op, req).await?;
        let status = response.status();
        let reply =
            xml::parse(response.body()).ok_or_else(|| op.unclear(0, "OpenSRS returned an invalid XML response"))?;
        let code = reply["response_code"]
            .as_str()
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|n| *n >= 200)
            .ok_or_else(|| op.unclear(0, "Invalid OpenSRS response code"))?;
        let success = flag(&reply["is_success"]);
        if status.is_server_error() || status.as_u16() == 408 || status.is_redirection() || code >= 500 || code == 408 {
            return Err(op.unclear(code, "OpenSRS service error"));
        }
        if code > 299 {
            if success == Some(true) || (!matches!(op, Operation::Read) && success.is_none()) {
                return Err(op.unclear(code, "Conflicting OpenSRS response"));
            }
            return Err(refused(op, code, reply["response_text"].as_str().unwrap_or_default()));
        }
        if !status.is_success() {
            return Err(op.unclear(status.as_u16(), "Unexpected OpenSRS HTTP status"));
        }
        let confirmed = match op {
            Operation::Read => true,
            Operation::Update => {
                let detail = domain.map(|d| &reply["attributes"]["details"][d]["is_success"]);
                code == 220
                    || match detail {
                        Some(v) if !v.is_null() => flag(v).is_some(),
                        _ => success.is_some(),
                    }
            }
            Operation::Purchase | Operation::Transfer | Operation::Renew | Operation::Dnssec => success == Some(true),
            _ => success.is_some(),
        };
        if !confirmed {
            return Err(op.unclear(code, "Missing OpenSRS confirmation"));
        }
        Ok(reply)
    }
    async fn register(
        &self,
        domain: &str,
        p: Option<Purchase<'_>>,
        auth: Option<&str>,
        price: Option<f64>,
        registrant: Option<&Contact>,
    ) -> Result<String> {
        let mut contacts = json!({});
        let mut hosts: &[String] = &[];
        let mut years = 1;
        let mut renew = false;
        let (op, kind) = if let Some(p) = p {
            contacts = json!({"owner":contact(p.owner),"admin":contact(p.admin.unwrap_or(p.owner)),
                "tech":contact(p.tech.unwrap_or(p.owner)),"billing":contact(p.billing.unwrap_or(p.owner))});
            hosts = if p.nameservers.is_empty() { &self.default_nameservers } else { p.nameservers };
            years = p.years;
            renew = p.auto_renew;
            (Operation::Purchase, "new")
        } else {
            if let Some(registrant) = registrant {
                let registrant = contact(registrant);
                contacts = json!({"owner":registrant,"admin":registrant,"tech":registrant,"billing":registrant});
            }
            (Operation::Transfer, "transfer")
        };
        let mut attrs = json!({"domain":domain,"periodYears":years,"contact_set":contacts,"custom_tech_contact":0,
            "custom_nameservers":u8::from(!hosts.is_empty()),"reg_username":self.username,"reg_password":self.password,
            "reg_type":kind,"handle":"process","f_whois_privacy":1,"auto_renew":u8::from(renew)});
        if let Some(code) = auth.filter(|s| !s.is_empty() && *s != "0") {
            attrs["auth_info"] = json!(code);
        }
        if !hosts.is_empty() {
            attrs["nameserver_list"] = json!(hosts);
        }
        if let Some(price) = price {
            if !price.is_finite() {
                return Err(Kind::Domain.error(0, "Invalid purchase price"));
            }
            attrs["premium_price_to_display"] = json!(price);
        }
        let v = self.send(op, "SW_REGISTER", None, attrs).await?;
        receipt(&v["attributes"]["id"], op)
    }
}

#[async_trait]
impl Registrar for OpenSrs {
    fn name(&self) -> &'static str {
        "opensrs"
    }
    async fn available(&self, domains: &[String]) -> Result<IndexMap<String, bool>> {
        let mut out = IndexMap::new();
        for domain in domains {
            if out.contains_key(domain) {
                continue;
            }
            let r = self.send(Operation::Read, "LOOKUP", None, json!({"domain":domain})).await?;
            out.insert(domain.clone(), r["response_code"] == "210");
        }
        Ok(out)
    }
    async fn purchase(&self, domain: &str, p: Purchase<'_>) -> Result<String> {
        let price = p.price;
        self.register(domain, Some(p), None, price, None).await
    }
    async fn transfer(
        &self,
        domain: &str,
        auth: &str,
        price: Option<f64>,
        registrant: Option<&Contact>,
    ) -> Result<String> {
        self.register(domain, None, Some(auth), price, registrant).await
    }
    async fn cancel_purchase(&self) -> Result<bool> {
        let attrs = json!({"to_date":OffsetDateTime::now_utc().unix_timestamp(),"status":["declined","pending"]});
        let v = self.send(Operation::Cancel, "CANCEL_PENDING_ORDERS", None, attrs).await?;
        Ok(v["is_success"] == "1")
    }
    async fn tlds(&self) -> Result<Vec<String>> {
        Ok(vec![])
    }
    async fn update_nameservers(&self, domain: &str, hosts: &[String]) -> Result<Nameservers> {
        let v = self
            .send(
                Operation::Nameservers,
                "ADVANCED_UPDATE_NAMESERVERS",
                Some(domain),
                json!({"assign_ns":hosts,"op_type":"assign"}),
            )
            .await?;
        Ok(Nameservers {
            successful: v["is_success"] == "1",
            code: v["response_code"].as_str().and_then(|s| s.parse().ok()),
            nameservers: hosts.to_vec(),
            text: v["response_text"].as_str().map(String::from),
        })
    }
    async fn remove_dnssec(&self, domain: &str) -> Result<()> {
        self.send(Operation::Dnssec, "SET_DNSSEC_INFO", None, json!({"domain":domain,"dnssec":[]})).await?;
        Ok(())
    }
    async fn update_domain(&self, domain: &str, d: UpdateDetails) -> Result<bool> {
        if d.privacy.is_some() {
            return Err(Kind::Domain.error(400, "Updating privacy is not supported"));
        }
        let renew = d.auto_renew.ok_or_else(|| Kind::Domain.error(400, "Details must include autoRenew"))?;
        let attrs = json!({"data":"expire_action","affect_domains":0,"auto_renew":u8::from(renew),"let_expire":u8::from(!renew)});
        let v = self.send(Operation::Update, "MODIFY", Some(domain), attrs).await?;
        if v["response_code"] == "220" {
            return Ok(true);
        }
        Ok(flag(&v["attributes"]["details"][domain]["is_success"]).unwrap_or(v["is_success"] == "1"))
    }
    async fn get_domain(&self, domain: &str) -> Result<Domain> {
        let v = self.send(Operation::Read, "GET", Some(domain), json!({"type":"all_info","clean_ca_subset":1})).await?;
        if flag(&v["is_success"]) != Some(true) {
            return Err(Kind::Domain.error(0, "OpenSRS did not confirm the domain lookup"));
        }
        let a = &v["attributes"];
        let nameservers = a["nameserver_list"].as_array().map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    row["name"].as_str().map(str::trim).filter(|s| !s.is_empty() && *s != "0").map(String::from)
                })
                .collect()
        });
        Ok(Domain {
            domain: domain.into(),
            created_at: date(&a["registry_createdate"], Operation::Read)?,
            expires_at: date(&a["registry_expiredate"], Operation::Read)?,
            auto_renew: flag(&a["auto_renew"]),
            nameservers,
            privacy: None,
        })
    }
    async fn renew(&self, domain: &str, years: u32) -> Result<Renewal> {
        let expiry = self
            .get_domain(domain)
            .await?
            .expires_at
            .ok_or_else(|| Kind::Domain.error(0, "Missing OpenSRS registry expiration date"))?;
        let attrs = json!({"domain":domain,"auto_renew":0,"currentexpirationyear":expiry.year(),"periodYears":years,"handle":"process"});
        let v = self.send(Operation::Renew, "RENEW", None, attrs).await?;
        let a = &v["attributes"];
        Ok(Renewal {
            order_id: Some(receipt(&a["order_id"], Operation::Renew)?),
            expires_at: date(&a["registration expiration date"], Operation::Renew)?,
        })
    }
    async fn get_auth_code(&self, domain: &str) -> Result<String> {
        let r = self.send(Operation::Read, "GET", Some(domain), json!({"type":"domain_auth_info"})).await?;
        r["attributes"]["domain_auth_info"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| Kind::Domain.error(404, "Auth code not found in response"))
    }
    async fn check_transfer_status(&self, domain: &str) -> Result<TransferStatus> {
        let r = self
            .send(
                Operation::Read,
                "CHECK_TRANSFER",
                None,
                json!({"domain":domain,"check_status":1,"get_request_address":0}),
            )
            .await?;
        let a = &r["attributes"];
        let status = if a["noservice"] == "1" {
            Status::ServiceUnavailable
        } else if a["transferrable"] == "1" {
            Status::Transferrable
        } else {
            match a["status"].as_str() {
                Some("pending_owner") => Status::PendingOwner,
                Some("pending_admin") => Status::PendingAdmin,
                Some("pending_registry") => Status::PendingRegistry,
                Some("completed") => Status::Completed,
                Some("cancelled") => Status::Cancelled,
                _ => Status::NotTransferrable,
            }
        };
        Ok(TransferStatus {
            status,
            reason: a["reason"].as_str().map(String::from),
            timestamp: date(&a["timestamp"], Operation::Read)?,
        })
    }
    async fn get_price(&self, domain: &str, years: u32, kind: Registration, ttl: i64) -> Result<Price> {
        let kind = match kind {
            Registration::New => "new",
            Registration::Renewal => "renewal",
            Registration::Transfer => "transfer",
            Registration::Trade => "trade",
        };
        let key = format!("{domain}_{years}_{kind}");
        if let Some(price) = self.cache.load(&key, ttl).await? {
            return Ok(price);
        }
        let missing = || Kind::PriceNotFound.error(400, format!("Price not found for domain: {domain}"));
        let v = match self
            .send(Operation::Read, "GET_PRICE", None, json!({"domain":domain,"periodYears":years,"reg_type":kind}))
            .await
        {
            Err(Error::Failed { code: 400, .. }) => return Err(missing()),
            other => other?,
        };
        let price = v["attributes"]["price"].as_str().and_then(|s| s.parse().ok()).ok_or_else(missing)?;
        let quote = Price { price, premium: false };
        self.cache.save(&key, &quote).await?;
        Ok(quote)
    }
    async fn suggest(&self, query: &[String], s: Search<'_>) -> Result<IndexMap<String, Suggestion>> {
        if let (Some(min), Some(max)) = (s.min, s.max)
            && min > max
        {
            return Err(Kind::Domain
                .error(0, format!("Invalid price range: priceMin ({min}) must be less than priceMax ({max}).")));
        }
        if s.premium == Some(false) && (s.min.is_some() || s.max.is_some()) {
            return Err(
                Kind::Domain.error(0, "Invalid price range: prices cannot be set when filterType is 'suggestion'.")
            );
        }
        let mut attrs = json!({"services":["suggestion","premium","lookup"],"searchstring":query.join(" "),"skip_registry_lookup":1});
        let mut overrides = json!({});
        let services = [("premium", true), ("suggestion", false)];
        if !s.tlds.is_empty() {
            let tlds: Vec<_> = s.tlds.iter().map(|t| format!(".{}", t.trim_start_matches('.'))).collect();
            attrs["tlds"] = json!(tlds);
            for (key, premium) in services {
                if s.premium != Some(!premium) {
                    overrides[key]["tlds"] = json!(tlds);
                }
            }
            overrides["lookup"]["tlds"] = json!(tlds);
        }
        if let Some(limit) = s.limit.filter(|n| *n > 0) {
            for (key, premium) in services {
                if s.premium != Some(!premium) {
                    overrides[key]["maximum"] = json!(limit);
                }
            }
        }
        if let Some(min) = s.min {
            overrides["premium"]["price_min"] = json!(min);
        }
        if let Some(max) = s.max {
            overrides["premium"]["price_max"] = json!(max);
        }
        if overrides != json!({}) {
            attrs["service_override"] = overrides;
        }
        let v = self.send(Operation::Read, "NAME_SUGGEST", None, attrs).await?;
        let mut out = IndexMap::new();
        for (key, premium) in services.into_iter().rev() {
            if s.premium == Some(!premium) {
                continue;
            }
            for item in v["attributes"][key]["items"].as_array().into_iter().flatten() {
                if s.limit == Some(out.len()) && (!premium || !out.is_empty()) {
                    break;
                }
                let Some(domain) = item["domain"].as_str().filter(|s| !s.is_empty()) else { continue };
                let status = item["status"].as_str();
                let available = if premium {
                    status == Some("available")
                } else {
                    let status = status.or_else(|| item["availability"].as_str()).unwrap_or_default();
                    matches!(status.to_ascii_lowercase().as_str(), "1" | "true" | "available")
                };
                let price = if premium { item["price"].as_str().and_then(|s| s.parse().ok()) } else { None };
                out.insert(domain.into(), Suggestion { available, price, premium, ..Default::default() });
            }
        }
        Ok(out)
    }
}
