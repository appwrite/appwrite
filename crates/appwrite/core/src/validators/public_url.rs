//! `Appwrite\Network\Validator\PublicURL`: an http(s) URL whose host is a known public domain (or an
//! IP literal) that resolves, and only to addresses Appwrite may connect to on a user's behalf.

use std::net::IpAddr;
use std::sync::OnceLock;

use php_std::url::parse_url;
use serde_json::Value;
use utopia_client::destinations::{Destinations, IpRange, PublicInternet};
use utopia_dns::lookup::{Lookup, Recursive};
use utopia_domains::Domain;
use utopia_validators::object::{Url, Validator};

use crate::platform::Context;
use crate::{Error, Result};

/// The optional parameter `name`, empty when it was not sent.
pub async fn optional(context: &Context, name: &str) -> Result<String> {
    let value = match context.param(name) {
        None | Some(Value::Null) => return Ok(String::new()),
        Some(value) => value,
    };
    let format = Url { allowed_schemes: vec!["http".to_owned(), "https".to_owned()], ..Url::default() };
    format.check(value).map_err(|description| Error::invalid_param(name, &description))?;
    let url = php_std::value::to_string(value).unwrap_or_default();
    let host =
        parse_url(url.as_bytes()).and_then(|url| url.host().map(|host| String::from_utf8_lossy(&host).into_owned()));
    let host = host.unwrap_or_default();
    let literal = host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok();
    if !literal && !Domain::new(&host).is_ok_and(|domain| domain.is_known()) {
        return Err(Error::invalid_param(name, &format!("Hostname '{host}' is not a known public domain.")));
    }
    resolve(&host).await?.map_err(|reason| Error::invalid_param(name, &reason))?;
    Ok(url)
}

/// `PublicHostname::isValid()`, with the reason of a refusal.
pub async fn resolve(host: &str) -> Result<std::result::Result<(), String>> {
    Ok(address(host).await?.map(|_| ()))
}

/// Return the first address only after all destinations have passed validation.
/// Use this address directly when opening a connection to the validated host.
pub async fn address(host: &str) -> Result<std::result::Result<IpAddr, String>> {
    let network = network()?;
    let host = host.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B', '[', ']']).to_lowercase();
    if host.is_empty() {
        return Ok(Err("Hostname is empty.".to_owned()));
    }
    let literal = host.parse::<IpAddr>().is_ok();
    let addresses = if literal { vec![host.clone()] } else { network.lookup.addresses(&host).await };
    for address in &addresses {
        if !address.parse().is_ok_and(|address| network.destinations.allows(address)) {
            return Ok(Err(if literal {
                format!("Address {host} is in a private or reserved range.")
            } else {
                format!("Hostname {host} resolves to private or reserved address {address}.")
            }));
        }
    }
    Ok(addresses
        .first()
        .and_then(|address| address.parse().ok())
        .ok_or_else(|| format!("Hostname {host} does not resolve.")))
}

/// The `publicHostname` resource: public addresses plus the ranges
/// `_APP_ALLOWED_INTERNAL_ADDRESSES` lists, resolved through `_APP_DNS_EXTERNAL`, falling back to
/// `_APP_DNS`, never the container's own resolver.
struct Network {
    destinations: PublicInternet,
    lookup: Recursive,
}

/// Shared by the process. A malformed setting fails each request that needs it, as PHP's resource
/// throws.
fn network() -> Result<&'static Network> {
    static NETWORK: OnceLock<std::result::Result<Network, String>> = OnceLock::new();
    let built = NETWORK.get_or_init(|| {
        let ranges = utopia_system::env_or("_APP_ALLOWED_INTERNAL_ADDRESSES", "");
        let ranges = entries(&ranges)
            .map(IpRange::parse)
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        let internal = utopia_system::env_or("_APP_DNS", "8.8.8.8");
        let servers = utopia_system::env_or("_APP_DNS_EXTERNAL", &internal);
        let servers = entries(&servers).collect::<Vec<_>>();
        let lookup = Recursive::new(&servers).map_err(|error| error.to_string())?;
        Ok(Network { destinations: PublicInternet::with_allowed(ranges), lookup })
    });
    built.as_ref().map_err(|error| Error::internal(error.clone()))
}

fn entries(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|entry| !entry.is_empty() && *entry != "0")
}
