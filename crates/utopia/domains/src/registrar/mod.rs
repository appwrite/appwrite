//! Async registrar contract. Reconcile an unconfirmed change with the provider before retrying.
use async_trait::async_trait;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use time::OffsetDateTime;

mod mock;
pub use mock::Mock;

/// The PHP registrar exception classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// General registrar error.
    Domain,
    /// Authentication failed.
    Auth,
    /// The domain is already registered.
    DomainTaken,
    /// No such domain.
    DomainNotFound,
    /// Transfer refused.
    DomainNotTransferable,
    /// Invalid transfer authorization.
    InvalidAuthCode,
    /// Invalid registration details.
    InvalidContact,
    /// Unsupported duration.
    InvalidPeriod,
    /// No quote.
    PriceNotFound,
    /// Provider throttling.
    RateLimit,
    /// Unsupported suffix.
    UnsupportedTld,
}

/// A refusal is distinct from a change whose outcome could not be established.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A local error, failed read or confirmed refusal.
    #[error("{message}")]
    Failed {
        /// PHP exception class.
        kind: Kind,
        /// Provider or HTTP code, zero if absent.
        code: u16,
        /// Safe diagnostic.
        message: String,
    },
    /// The provider may have applied the operation. Never retry automatically.
    #[error("{operation} unconfirmed: {message}")]
    Unconfirmed {
        /// Operation to reconcile.
        operation: &'static str,
        /// Provider or HTTP code, zero if absent.
        code: u16,
        /// Safe diagnostic.
        message: String,
        /// Empty when PHP would have returned a missing order as an empty string.
        order_id: Option<String>,
    },
    /// A price cache operation failed.
    #[error("Price cache failed")]
    Cache(#[from] utopia_cache::Error),
}
impl Kind {
    fn error(self, code: u16, message: impl Into<String>) -> Error {
        Error::Failed { kind: self, code, message: message.into() }
    }
}
/// Result of a registrar operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Registrant details. Never log contacts.
#[derive(Clone, Default)]
pub struct Contact {
    /// Given name.
    pub firstname: String,
    /// Family name.
    pub lastname: String,
    /// International telephone number.
    pub phone: String,
    /// Verification address.
    pub email: String,
    /// Street address.
    pub address1: String,
    /// Additional address line.
    pub address2: String,
    /// Additional address line.
    pub address3: String,
    /// Locality.
    pub city: String,
    /// State or province.
    pub state: String,
    /// Country code.
    pub country: String,
    /// Postal code.
    pub postalcode: String,
    /// Organization.
    pub org: String,
    /// Explicit owner, defaulting to given and family names.
    pub owner: Option<String>,
}
/// The owner supplies each omitted contact.
pub struct Purchase<'a> {
    /// Registrant.
    pub owner: &'a Contact,
    /// Administrative contact.
    pub admin: Option<&'a Contact>,
    /// Technical contact.
    pub tech: Option<&'a Contact>,
    /// Billing contact.
    pub billing: Option<&'a Contact>,
    /// Registration term.
    pub years: u32,
    /// Empty selects the adapter defaults.
    pub nameservers: &'a [String],
    /// Request automatic renewal.
    pub auto_renew: bool,
    /// Agreed purchase price.
    pub price: Option<f64>,
}
impl<'a> Purchase<'a> {
    /// Register for one year without automatic renewal.
    pub fn new(owner: &'a Contact) -> Self {
        Self {
            owner,
            admin: None,
            tech: None,
            billing: None,
            years: 1,
            nameservers: &[],
            auto_renew: false,
            price: None,
        }
    }
}
/// Domain details as reported by a registrar.
#[derive(Debug, Default)]
pub struct Domain {
    /// Registered name.
    pub domain: String,
    /// Creation time.
    pub created_at: Option<OffsetDateTime>,
    /// Expiration time.
    pub expires_at: Option<OffsetDateTime>,
    /// Automatic renewal.
    pub auto_renew: Option<bool>,
    /// Delegated hosts.
    pub nameservers: Option<Vec<String>>,
    /// WHOIS privacy.
    pub privacy: Option<bool>,
}
/// Only supplied fields change.
#[derive(Default, Copy, Clone)]
pub struct UpdateDetails {
    /// Automatic renewal.
    pub auto_renew: Option<bool>,
    /// WHOIS privacy.
    pub privacy: Option<bool>,
}
impl UpdateDetails {
    fn validate(self) -> Result<()> {
        if self.auto_renew.is_none() && self.privacy.is_none() {
            return Err(Kind::Domain.error(400, "Details must include autoRenew or privacy"));
        }
        Ok(())
    }
}
/// A nameserver update can return an explicit negative acknowledgement.
#[derive(Debug, Default)]
pub struct Nameservers {
    /// Whether the update succeeded.
    pub successful: bool,
    /// Submitted or returned hosts.
    pub nameservers: Vec<String>,
    /// Response code.
    pub code: Option<u16>,
    /// Response text.
    pub text: Option<String>,
}
/// Reason for a price quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    /// Initial registration.
    New,
    /// Transfer in.
    Transfer,
    /// Extend the registration.
    Renewal,
    /// Change of owner.
    Trade,
}
/// Quote for the whole term.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Price {
    /// Price in provider currency.
    pub price: f64,
    /// Premium listing.
    pub premium: bool,
}
/// Search restrictions.
#[derive(Default)]
pub struct Search<'a> {
    /// Suffixes with or without leading dots.
    pub tlds: &'a [String],
    /// Maximum results.
    pub limit: Option<usize>,
    /// Restrict results to premium or standard listings.
    pub premium: Option<bool>,
    /// Minimum price.
    pub min: Option<i64>,
    /// Maximum price.
    pub max: Option<i64>,
}
impl Search<'_> {
    fn accepts(&self, price: f64) -> bool {
        self.min.is_none_or(|v| price >= v as f64) && self.max.is_none_or(|v| price <= v as f64)
    }
}
/// A suggested domain.
#[derive(Default, Debug)]
pub struct Suggestion {
    /// Purchasable now.
    pub available: bool,
    /// Purchase price if known.
    pub price: Option<f64>,
    /// Renewal price if known.
    pub renewal_price: Option<f64>,
    /// Provider listing type.
    pub purchase_type: Option<String>,
    /// Premium listing.
    pub premium: bool,
}
/// Renewal receipt.
#[derive(Debug)]
pub struct Renewal {
    /// Provider order.
    pub order_id: Option<String>,
    /// New expiry.
    pub expires_at: Option<OffsetDateTime>,
}
/// Transfer progress.
#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    /// Eligible.
    Transferrable,
    /// Ineligible.
    NotTransferrable,
    /// Waiting for owner.
    PendingOwner,
    /// Waiting for admin.
    PendingAdmin,
    /// Waiting for registry.
    PendingRegistry,
    /// Completed.
    Completed,
    /// Cancelled.
    Cancelled,
    /// Status unavailable.
    ServiceUnavailable,
}
/// Transfer state and provider context.
#[derive(Debug)]
pub struct TransferStatus {
    /// Current state.
    pub status: Status,
    /// Explanation.
    pub reason: Option<String>,
    /// Reported time.
    pub timestamp: Option<OffsetDateTime>,
}
/// Contact awaiting email verification.
#[derive(Clone, Default)]
pub struct Verification {
    /// Verification identifier.
    pub id: String,
    /// Destination.
    pub email: String,
    /// Domains affected by suspension.
    pub domains: Vec<String>,
    /// Deadline.
    pub verify_by: Option<OffsetDateTime>,
    /// Request time.
    pub created_at: Option<OffsetDateTime>,
}
/// Optional cache scoped to one registrar.
#[derive(Default)]
pub struct Cache(Option<Arc<dyn utopia_cache::DynAdapter>>);
impl Cache {
    /// Use a separate namespace for each provider. Native entries use
    /// `rust:domain:` so PHP can keep its incompatible values under `domain:`.
    pub fn new(adapter: impl utopia_cache::DynAdapter + 'static) -> Self {
        Self(Some(Arc::new(adapter)))
    }
    // Allocate the prefixed key once and preserve Utopia Cache's ASCII case folding.
    fn key(key: &str) -> String {
        Self::key_with_term(key, None)
    }
    fn key_with_term(key: &str, years: Option<u32>) -> String {
        use std::fmt::Write;
        const PREFIX: &str = "rust:domain:";
        // Leave room for the separator and every digit of a u32.
        let suffix = if years.is_some() { 1 + u32::MAX.ilog10() as usize + 1 } else { 0 };
        let mut out = String::with_capacity(PREFIX.len() + key.len() + suffix);
        out.push_str(PREFIX);
        out.push_str(key);
        out.make_ascii_lowercase();
        if let Some(years) = years {
            write!(out, "_{years}").expect("writing to a String");
        }
        out
    }
    fn now() -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
    }
    async fn load<T: serde::de::DeserializeOwned>(&self, key: &str, ttl: i64) -> Result<Option<T>> {
        self.load_with_term(key, None, ttl).await
    }
    async fn load_with_term<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
        years: Option<u32>,
        ttl: i64,
    ) -> Result<Option<T>> {
        match &self.0 {
            Some(c) => {
                let bytes = c.dyn_load_bytes(&Self::key_with_term(key, years), "").await?;
                Ok(bytes.and_then(|b| utopia_cache::Native.decode(&b, ttl, Self::now())))
            }
            None => Ok(None),
        }
    }
    async fn save<T: Serialize + Sync>(&self, key: &str, value: &T) -> Result<()> {
        if let Some(c) = &self.0 {
            let bytes = utopia_cache::Native.encode(value, Self::now())?;
            c.dyn_save_bytes(&Self::key(key), &bytes, "", 0).await?;
        }
        Ok(())
    }
    /// Invalidate a price or availability entry.
    pub async fn purge(&self, key: &str) -> Result<bool> {
        match &self.0 {
            Some(c) => Ok(c.dyn_purge(&Self::key(key), "").await?),
            None => Ok(false),
        }
    }
}
/// A DS record: the digest of a zone's DNSSEC key, published by the registry (RFC 4034 section 5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelegationSigner {
    /// Short number that finds the key.
    pub key_tag: u16,
    /// IANA DNSSEC algorithm number of the key.
    pub algorithm: u8,
    /// IANA DS digest type.
    pub digest_type: u8,
    digest: String,
}
impl DelegationSigner {
    /// A record with a hex digest, in either case.
    pub fn new(key_tag: u16, algorithm: u8, digest_type: u8, digest: &str) -> Self {
        Self { key_tag, algorithm, digest_type, digest: digest.to_ascii_uppercase() }
    }
    /// Uppercase hex.
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

/// PHP Registrar and its adapter share one interface.
#[async_trait]
pub trait Registrar: Send + Sync {
    /// Provider identifier.
    fn name(&self) -> &'static str;
    /// Check once per distinct domain.
    async fn available(&self, domains: &[String]) -> Result<IndexMap<String, bool>>;
    /// Register a domain and return its order.
    async fn purchase(&self, domain: &str, options: Purchase<'_>) -> Result<String>;
    /// Find related domains.
    async fn suggest(&self, query: &[String], search: Search<'_>) -> Result<IndexMap<String, Suggestion>>;
    /// Supported suffixes.
    async fn tlds(&self) -> Result<Vec<String>>;
    /// Read registration details.
    async fn get_domain(&self, domain: &str) -> Result<Domain>;
    /// Change selected settings.
    async fn update_domain(&self, domain: &str, details: UpdateDetails) -> Result<bool>;
    /// Change delegation.
    async fn update_nameservers(&self, domain: &str, hosts: &[String]) -> Result<Nameservers>;
    /// The DS records of a domain at the registry, where supported.
    async fn get_delegation_signers(&self, _domain: &str) -> Result<Vec<DelegationSigner>> {
        Err(Kind::Domain.error(0, "Method not implemented"))
    }
    /// Add a DS record at the registry, next to those the domain has, where supported.
    /// Resolvers then reject answers from nameservers that do not sign with its key.
    async fn add_delegation_signer(&self, _domain: &str, _signer: &DelegationSigner) -> Result<()> {
        Err(Kind::Domain.error(0, "Method not implemented"))
    }
    /// Remove one DS record from the registry, where supported.
    /// Resolvers can keep the removed record until its TTL expires.
    async fn remove_delegation_signer(&self, _domain: &str, _signer: &DelegationSigner) -> Result<()> {
        Err(Kind::Domain.error(0, "Method not implemented"))
    }
    /// Turn off DNSSEC by removing every DS record from the registry.
    /// Resolvers can keep the removed records until their TTL expires.
    async fn remove_dnssec(&self, domain: &str) -> Result<()>;
    /// List pending verifications if supported.
    async fn get_unverified_contacts(&self) -> Result<Vec<Verification>> {
        Ok(vec![])
    }
    /// Request another verification email if supported.
    async fn resend_verification(&self, _id: &str) -> Result<bool> {
        Ok(false)
    }
    /// Quote a registration, accepting cached prices up to ttl seconds old.
    async fn get_price(&self, domain: &str, years: u32, kind: Registration, ttl: i64) -> Result<Price>;
    /// Extend registration.
    async fn renew(&self, domain: &str, years: u32) -> Result<Renewal>;
    /// Check that the registrar accepts this registrant for the domain, without calling its API.
    /// `None` stands for the registrar's account defaults.
    fn validate_registrant(&self, _domain: &str, _registrant: Option<&Contact>) -> Result<()> {
        Ok(())
    }
    /// Transfer in and return the order. Without a contact, the registrar's account defaults apply.
    async fn transfer(
        &self,
        domain: &str,
        auth_code: &str,
        price: Option<f64>,
        contact: Option<&Contact>,
    ) -> Result<String>;
    /// Retrieve transfer authorization.
    async fn get_auth_code(&self, domain: &str) -> Result<String>;
    /// Check transfer progress.
    async fn check_transfer_status(&self, domain: &str) -> Result<TransferStatus>;
    /// Cancel pending orders where supported.
    async fn cancel_purchase(&self) -> Result<bool>;
}

mod namecom;
pub use namecom::NameCom;
mod openprovider;
pub use openprovider::Openprovider;
mod opensrs;
pub use opensrs::OpenSrs;

use std::time::Duration;
use utopia_client::{Adapter, Bytes, HyperAdapter, Request, Response};

struct Http {
    endpoint: String,
    client: Arc<dyn Adapter>,
    timeout: Duration,
}
impl Http {
    fn new(endpoint: &str) -> Self {
        Self { endpoint: endpoint.into(), client: Arc::new(HyperAdapter::new()), timeout: Duration::from_secs(10) }
    }
    fn endpoint(&mut self, endpoint: &str) {
        let host = endpoint.strip_prefix("http://").or_else(|| endpoint.strip_prefix("https://")).unwrap_or(endpoint);
        self.endpoint = format!("https://{host}");
    }
    async fn send(&self, op: Operation, request: Request<Bytes>) -> Result<Response<Bytes>> {
        self.client.send(request, Some(self.timeout)).await.map_err(|error| {
            let reason = match error {
                utopia_client::Error::Timeout(_) => "Request timed out",
                _ => "Failed to send request",
            };
            op.unclear(0, reason)
        })
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Read,
    Purchase,
    Transfer,
    Renew,
    Update,
    Nameservers,
    AddSigner,
    RemoveSigner,
    Dnssec,
    Resend,
    Cancel,
}
impl Operation {
    fn unclear(self, code: u16, message: &str) -> Error {
        let operation = match self {
            Self::Read => return Kind::Domain.error(code, message),
            Self::Purchase => "purchase",
            Self::Transfer => "transfer",
            Self::Renew => "renew",
            Self::Update => "updateDomain",
            Self::Nameservers => "updateNameservers",
            Self::AddSigner => "addDelegationSigner",
            Self::RemoveSigner => "removeDelegationSigner",
            Self::Dnssec => "removeDnssec",
            Self::Resend => "resendVerification",
            Self::Cancel => "cancelPurchase",
        };
        Error::Unconfirmed { operation, code, message: message.into(), order_id: None }
    }
    fn missing_order(self) -> Error {
        let mut error = self.unclear(0, "Missing order ID");
        if let Error::Unconfirmed { order_id, .. } = &mut error {
            *order_id = Some(String::new());
        }
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn native_prices_leave_php_entries_untouched() {
        let cache = Cache::new(utopia_cache::Memory::new());
        let backend = cache.0.as_ref().unwrap();
        let php_key = "domain:example.net_1";
        let php = br#"{"price":9.99,"premium":false}"#;
        assert!(backend.dyn_save_bytes(php_key, php, "", 0).await.unwrap());

        let key = "Example.NET_1";
        assert_eq!(Cache::key(key), "rust:domain:example.net_1");
        for years in [1, 2, 10, u32::MAX] {
            assert_eq!(Cache::key_with_term("Example.NET", Some(years)), Cache::key(&format!("Example.NET_{years}")));
        }
        assert_eq!(cache.load::<Price>(key, 60).await.unwrap(), None);
        let price = Price { price: 12.99, premium: true };
        cache.save(key, &price).await.unwrap();
        assert_eq!(cache.load::<Price>(key, 60).await.unwrap(), Some(price));
        assert_eq!(backend.dyn_load_bytes(php_key, "").await.unwrap().as_deref(), Some(php.as_slice()));

        assert!(cache.purge(key).await.unwrap());
        assert_eq!(backend.dyn_load_bytes(php_key, "").await.unwrap().as_deref(), Some(php.as_slice()));
    }
}
