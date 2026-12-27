//! `Appwrite\SMTP\Validator\Host`: the servers a project's mails may be sent through.

use std::sync::OnceLock;

use utopia_client::{IpRange, PublicInternet};
use utopia_smtp::{HostValidator, PublicHostname, RecursiveLookup};
use utopia_system::{env, env_or};

use appwrite_core::{Error, ErrorType, Result};

/// The `publicHostname` resource, shared by the process: public addresses, plus the ranges
/// `_APP_ALLOWED_INTERNAL_ADDRESSES` lists, looked up through `_APP_DNS_EXTERNAL` or `_APP_DNS`,
/// never the container's own resolver. A malformed setting fails each request that needs it.
fn hostname() -> Result<&'static PublicHostname> {
    static HOSTNAME: OnceLock<std::result::Result<PublicHostname, String>> = OnceLock::new();
    let hostname = HOSTNAME.get_or_init(|| {
        let ranges = env_or("_APP_ALLOWED_INTERNAL_ADDRESSES", "");
        let allowed = list(&ranges)
            .map(|range| IpRange::parse(range).map_err(|error| error.to_string()))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let servers = env("_APP_DNS_EXTERNAL").or_else(|| env("_APP_DNS")).unwrap_or_else(|| "8.8.8.8".to_owned());
        let servers: Vec<&str> = list(&servers).collect();
        let lookup = RecursiveLookup::new(&servers).map_err(|error| error.to_string())?;
        Ok(PublicHostname::new(PublicInternet::with_allowed(allowed), lookup))
    });
    hostname.as_ref().map_err(|error| Error::internal(error.clone()))
}

fn list(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|entry| !entry.is_empty())
}

/// Refuses a private address. The worker looks a server up again when it connects, so one that does
/// not resolve yet is kept.
pub(super) async fn check(host: &str) -> Result<()> {
    if host.is_empty() {
        return Ok(());
    }
    HostValidator::new(hostname()?)
        .validate_unresolved(host)
        .await
        .map_err(|reason| Error::with_message(ErrorType::GeneralArgumentInvalid, reason))
}
