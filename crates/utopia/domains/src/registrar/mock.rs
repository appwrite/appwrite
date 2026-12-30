use super::*;
use php_std::filter::{self, Options, Value};
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
struct State {
    purchased: IndexMap<String, bool>,
    transferred: Vec<String>,
    unverified: IndexMap<String, Verification>,
    signers: IndexMap<String, Vec<DelegationSigner>>,
}

/// In-memory registrar with the PHP fixture prices, availability and transfer states.
pub struct Mock {
    state: Mutex<State>,
    /// Additional unavailable domains can be appended here.
    pub taken: Vec<String>,
    /// Supported suffixes.
    pub supported: Vec<String>,
    /// Annual premium quotes, in suggestion order.
    pub premium: IndexMap<String, f64>,
    /// Standard annual price.
    pub default_price: f64,
    /// Optional price cache.
    pub cache: Cache,
}
impl Default for Mock {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            taken: ["google.com", "facebook.com", "amazon.com"].map(String::from).into(),
            supported: ["com", "net", "org", "io", "dev", "app"].map(String::from).into(),
            premium: IndexMap::from([
                ("premium.com".into(), 5000.),
                ("business.com".into(), 10000.),
                ("shop.net".into(), 2500.),
            ]),
            default_price: 12.99,
            cache: Cache::default(),
        }
    }
}
impl Mock {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("mock registry poisoned")
    }
    /// Domains in this account, including transfers.
    pub fn purchased_domains(&self) -> Vec<String> {
        self.state().purchased.keys().cloned().collect()
    }
    /// Transfers into this account.
    pub fn transferred_domains(&self) -> Vec<String> {
        self.state().transferred.clone()
    }
    /// Seed a pending verification.
    pub fn add_unverified_contact(&self, v: Verification) {
        self.state().unverified.insert(v.id.clone(), v);
    }
    /// Clear account state, preserving pricing and availability fixtures.
    pub fn reset(&self) {
        *self.state() = State::default();
    }
    fn free(&self, state: &State, d: &str) -> bool {
        !self.taken.iter().any(|name| name == d) && !state.purchased.contains_key(d)
    }
    fn missing(domain: &str) -> Error {
        Kind::Domain.error(404, format!("Domain {domain} not found in mock registry"))
    }
}

fn validate(c: &Contact) -> Result<()> {
    for (field, v) in [
        ("firstname", &c.firstname),
        ("lastname", &c.lastname),
        ("email", &c.email),
        ("phone", &c.phone),
        ("address1", &c.address1),
        ("city", &c.city),
        ("state", &c.state),
        ("postalcode", &c.postalcode),
        ("country", &c.country),
    ] {
        if v.is_empty() || v == "0" {
            return Err(Kind::InvalidContact.error(465, format!("Invalid contact: missing required field '{field}'")));
        }
    }
    let email = Value::Str(c.email.as_bytes().to_vec());
    if !filter::filter_var(&email, filter::FILTER_VALIDATE_EMAIL, &Options::Flags(0))
        .is_ok_and(|r| matches!(r.value, Value::Str(_)))
    {
        return Err(Kind::InvalidContact.error(465, "Invalid contact: invalid email format"));
    }
    Ok(())
}
fn digest(s: &str) -> String {
    String::from_utf8(php_std::string::md5_hex(s.as_bytes()).into()).expect("hex")
}
fn id(prefix: &str, domain: &str) -> String {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    format!("mock_{prefix}{}", digest(&format!("{domain}{now}")))
}
fn extend(t: OffsetDateTime, years: u32) -> Result<OffsetDateTime> {
    let year = i64::from(t.year()) + i64::from(years);
    let invalid = || Kind::InvalidPeriod.error(400, "Invalid registration term");
    let year = i32::try_from(year).map_err(|_| invalid())?;
    // PHP rolls February 29 over to March 1.
    t.replace_year(year).or_else(|_| (t + time::Duration::DAY).replace_year(year)).map_err(|_| invalid())
}

#[async_trait]
impl Registrar for Mock {
    async fn cancel_purchase(&self) -> Result<bool> {
        Ok(true)
    }
    fn name(&self) -> &'static str {
        "mock"
    }
    async fn available(&self, domains: &[String]) -> Result<IndexMap<String, bool>> {
        let state = self.state();
        Ok(domains.iter().map(|d| (d.clone(), self.free(&state, d))).collect())
    }
    async fn purchase(&self, domain: &str, p: Purchase<'_>) -> Result<String> {
        let mut state = self.state();
        if !self.free(&state, domain) {
            return Err(Kind::DomainTaken.error(485, format!("Domain {domain} is not available for registration")));
        }
        for c in [Some(p.owner), p.admin, p.tech, p.billing].into_iter().flatten() {
            validate(c)?;
        }
        state.purchased.insert(domain.into(), true);
        Ok(id("", domain))
    }
    async fn suggest(&self, query: &[String], s: Search<'_>) -> Result<IndexMap<String, Suggestion>> {
        let state = self.state();
        let limit = s.limit.unwrap_or(10);
        let mut out = IndexMap::new();
        if s.premium != Some(true) {
            let tlds = if s.tlds.is_empty() { &self.supported } else { s.tlds };
            let query = query.join("-");
            for tld in tlds.iter().take(limit) {
                let d = format!("{query}.{}", tld.trim_start_matches('.'));
                let available = self.free(&state, &d);
                out.insert(d, Suggestion { available, ..Default::default() });
            }
        }
        if s.premium != Some(false) {
            for (d, &price) in &self.premium {
                if out.len() >= limit {
                    break;
                }
                if s.accepts(price) {
                    out.insert(
                        d.clone(),
                        Suggestion {
                            available: self.free(&state, d),
                            price: Some(price),
                            premium: true,
                            ..Default::default()
                        },
                    );
                }
            }
        }
        Ok(out)
    }
    async fn tlds(&self) -> Result<Vec<String>> {
        Ok(self.supported.clone())
    }
    async fn get_domain(&self, domain: &str) -> Result<Domain> {
        let privacy = *self.state().purchased.get(domain).ok_or_else(|| Self::missing(domain))?;
        let now = OffsetDateTime::now_utc();
        Ok(Domain {
            domain: domain.into(),
            created_at: Some(now),
            expires_at: Some(extend(now, 1)?),
            auto_renew: Some(false),
            nameservers: Some(vec!["ns1.example.com".into(), "ns2.example.com".into()]),
            privacy: Some(privacy),
        })
    }
    async fn update_domain(&self, domain: &str, details: UpdateDetails) -> Result<bool> {
        let mut state = self.state();
        let privacy = state.purchased.get_mut(domain).ok_or_else(|| Self::missing(domain))?;
        details.validate()?;
        if let Some(value) = details.privacy {
            *privacy = value;
        }
        Ok(true)
    }
    async fn update_nameservers(&self, _domain: &str, hosts: &[String]) -> Result<Nameservers> {
        Ok(Nameservers { successful: true, nameservers: hosts.to_vec(), ..Default::default() })
    }
    async fn get_delegation_signers(&self, domain: &str) -> Result<Vec<DelegationSigner>> {
        Ok(self.state().signers.get(domain).cloned().unwrap_or_default())
    }
    async fn add_delegation_signer(&self, domain: &str, signer: &DelegationSigner) -> Result<()> {
        self.state().signers.entry(domain.into()).or_default().push(signer.clone());
        Ok(())
    }
    async fn remove_delegation_signer(&self, domain: &str, signer: &DelegationSigner) -> Result<()> {
        if let Some(signers) = self.state().signers.get_mut(domain) {
            signers.retain(|existing| existing.digest != signer.digest);
        }
        Ok(())
    }
    async fn remove_dnssec(&self, domain: &str) -> Result<()> {
        self.state().signers.shift_remove(domain);
        Ok(())
    }
    async fn get_unverified_contacts(&self) -> Result<Vec<Verification>> {
        Ok(self.state().unverified.values().cloned().collect())
    }
    async fn resend_verification(&self, id: &str) -> Result<bool> {
        Ok(self.state().unverified.contains_key(id))
    }
    async fn get_price(&self, domain: &str, years: u32, kind: Registration, ttl: i64) -> Result<Price> {
        if let Some(p) = self.cache.load(domain, ttl).await? {
            return Ok(p);
        }
        let price = if let Some(price) = self.premium.get(domain) {
            Price { price: price * f64::from(years), premium: true }
        } else {
            let (_, tld) = domain
                .rsplit_once('.')
                .ok_or_else(|| Kind::PriceNotFound.error(400, format!("Invalid domain format: {domain}")))?;
            if !self.supported.iter().any(|v| v == tld) {
                return Err(Kind::PriceNotFound.error(400, format!("TLD .{tld} is not supported")));
            }
            let multiplier = match kind {
                Registration::Renewal => 1.1,
                Registration::Trade => 1.2,
                _ => 1.,
            };
            Price { price: self.default_price * f64::from(years) * multiplier, premium: false }
        };
        self.cache.save(domain, &price).await?;
        Ok(price)
    }
    async fn renew(&self, domain: &str, years: u32) -> Result<Renewal> {
        let expiry = self.get_domain(domain).await?.expires_at;
        Ok(Renewal { order_id: Some(id("order_", domain)), expires_at: expiry.map(|t| extend(t, years)).transpose()? })
    }
    async fn transfer(
        &self,
        domain: &str,
        _auth_code: &str,
        _price: Option<f64>,
        _contact: Option<&Contact>,
    ) -> Result<String> {
        let mut state = self.state();
        if state.purchased.contains_key(domain) {
            return Err(Kind::DomainTaken.error(485, format!("Domain {domain} is already in this account")));
        }
        state.transferred.push(domain.into());
        state.purchased.insert(domain.into(), true);
        Ok(id("transfer_", domain))
    }
    async fn get_auth_code(&self, domain: &str) -> Result<String> {
        if !self.state().purchased.contains_key(domain) {
            return Err(Self::missing(domain));
        }
        Ok(format!("mock_{}", &digest(domain)[..8]))
    }
    async fn check_transfer_status(&self, domain: &str) -> Result<TransferStatus> {
        let state = self.state();
        let (status, reason) = if state.transferred.iter().any(|s| s == domain) {
            (Status::PendingRegistry, Some("Transfer in progress".into()))
        } else if state.purchased.contains_key(domain) {
            (Status::Completed, Some("Domain already exists in mock account".into()))
        } else {
            (Status::Transferrable, None)
        };
        Ok(TransferStatus { status, timestamp: reason.as_ref().map(|_| OffsetDateTime::now_utc()), reason })
    }
}
