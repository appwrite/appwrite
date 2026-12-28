//! Finding the addresses a hostname points to.

use std::future::Future;
use std::net::IpAddr;
use std::time::Duration;

use php_std::filter::{FILTER_VALIDATE_IP, Options, Value};
use utopia_client::{Destinations, PublicInternet};

use crate::Error;
use crate::client::Client;
use crate::message::{Message, Question, RCODE_NOERROR, RCODE_NXDOMAIN, Record};

/// Finds the addresses a hostname points to.
///
/// PHP: `Utopia\DNS\Lookup`.
pub trait Lookup: Send + Sync {
    /// Every `A` and `AAAA` address of `hostname`; none when it cannot be resolved.
    ///
    /// PHP: `addresses()`.
    fn addresses(&self, hostname: &str) -> impl Future<Output = Vec<String>> + Send;
}

/// Asks the given recursive resolvers in order, over TCP (no 512-byte
/// truncation, and IPv6 servers work), instead of the system resolver, so
/// names only the local network knows (`/etc/hosts`, search domains,
/// cluster services) never resolve.
///
/// A server that fails, cannot be reached, or answers anything but
/// `NOERROR` or `NXDOMAIN` for either family is skipped; when none answers
/// for both, the hostname resolves to nothing rather than half its
/// addresses.
///
/// PHP: `Utopia\DNS\Lookup\Recursive`.
#[derive(Debug, Clone)]
pub struct Recursive {
    servers: Vec<(String, u16)>,
}

impl Recursive {
    /// Resolvers given as `ip`, `ip:port`, `[ipv6]` or `[ipv6]:port` (port 53 by default).
    ///
    /// Fails with [`Error::InvalidArgument`] when none is given, or one is
    /// not an IP address with an optional valid port.
    ///
    /// PHP: `new Recursive($servers)`.
    pub fn new<S: AsRef<str>>(servers: &[S]) -> Result<Recursive, Error> {
        if servers.is_empty() {
            return Err(Error::invalid("At least one DNS server is required."));
        }
        let servers = servers.iter().map(|s| parse(s.as_ref())).collect::<Result<_, _>>()?;
        Ok(Recursive { servers })
    }

    /// The servers, as host and port.
    pub fn servers(&self) -> &[(String, u16)] {
        &self.servers
    }

    async fn ask(&self, host: &str, port: u16, hostname: &str) -> Option<Vec<String>> {
        let client = Client::new(host, port, Duration::from_secs(5), true).ok()?;
        let family = |ty| {
            let client = &client;
            async move {
                let response = client.query(&Message::query(Question::new(hostname, ty), None, true)).await.ok()?;
                let code = response.header().response_code;
                (code == RCODE_NOERROR || code == RCODE_NXDOMAIN).then_some((ty, response))
            }
        };
        // Each query has a connection of its own, so neither waits for the other.
        let (a, aaaa) = utopia_async::join!(family(Record::TYPE_A), family(Record::TYPE_AAAA));
        let mut addresses: Vec<String> = Vec::new();
        for (ty, response) in [a?, aaaa?] {
            for record in response.answers() {
                if record.ty() == ty {
                    let address = String::from_utf8_lossy(record.rdata()).into_owned();
                    if !addresses.contains(&address) {
                        addresses.push(address);
                    }
                }
            }
        }
        Some(addresses)
    }
}

impl Lookup for Recursive {
    async fn addresses(&self, hostname: &str) -> Vec<String> {
        for (host, port) in &self.servers {
            if let Some(addresses) = self.ask(host, *port, hostname).await {
                return addresses;
            }
        }
        Vec::new()
    }
}

/// Validates hostnames and IP literals against a [`PublicInternet`] SSRF destination policy using
/// a [`Lookup`] resolver (by default [`Recursive`], which queries
/// explicit upstream DNS servers over TCP and bypasses `/etc/hosts` and cluster search domains).
#[derive(Debug, Clone)]
pub struct PublicHostname<L = Recursive> {
    destinations: PublicInternet,
    lookup: L,
}

impl<L: Lookup> PublicHostname<L> {
    /// Creates a validator enforcing `destinations` over addresses returned by `lookup`.
    pub fn new(destinations: PublicInternet, lookup: L) -> Self {
        Self { destinations, lookup }
    }

    /// Returns every address `host` resolves to (may be empty if not resolvable yet), failing if
    /// `host` is empty or resolves to any disallowed address.
    pub async fn addresses(&self, host: &str) -> std::result::Result<Vec<IpAddr>, String> {
        let normalized = host.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B' | '[' | ']'));
        let normalized = normalized.to_ascii_lowercase();
        if normalized.is_empty() {
            return Err("Hostname is empty.".to_owned());
        }

        let (is_literal, addresses) = match normalized.parse::<IpAddr>() {
            Ok(ip) => (true, vec![ip]),
            Err(_) => {
                let resolved = self
                    .lookup
                    .addresses(&normalized)
                    .await
                    .into_iter()
                    .filter_map(|raw| raw.parse::<IpAddr>().ok())
                    .collect();
                (false, resolved)
            }
        };

        for &addr in &addresses {
            if !self.destinations.allows(addr) {
                return Err(if is_literal {
                    format!("Address {normalized} is in a private or reserved range.")
                } else {
                    format!("Hostname {normalized} resolves to private or reserved address {addr}.")
                });
            }
        }

        Ok(addresses)
    }

    /// Returns the first allowed address for `host`, failing if it does not resolve or resolves
    /// to any disallowed address.
    pub async fn address(&self, host: &str) -> std::result::Result<IpAddr, String> {
        let addresses = self.addresses(host).await?;
        let Some(&first) = addresses.first() else {
            let normalized = host
                .trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B' | '[' | ']'))
                .to_ascii_lowercase();
            return Err(format!("Hostname {normalized} does not resolve."));
        };
        Ok(first)
    }
}

/// `ip`, `ip:port`, `[ipv6]` or `[ipv6]:port`.
pub(crate) fn parse(server: &str) -> Result<(String, u16), Error> {
    let mut host = server;
    let mut digits = "53";
    if let Some(inner) = server.strip_prefix('[') {
        match inner.find(']') {
            None => host = "",
            Some(close) => {
                host = &inner[..close];
                let rest = &inner[close + 1..];
                if !rest.is_empty() {
                    digits = rest.strip_prefix(':').unwrap_or("");
                }
            }
        }
    } else if server.bytes().filter(|&b| b == b':').count() == 1 {
        let (h, d) = server.split_once(':').unwrap_or((server, ""));
        host = h;
        digits = d;
    }
    let valid_ip =
        php_std::filter::filter_var(&Value::Str(host.as_bytes().to_vec()), FILTER_VALIDATE_IP, &Options::Flags(0))
            .is_ok_and(|f| matches!(f.value, Value::Str(_)));
    let port = php_std::format::str_to_int(digits.as_bytes());
    if !valid_ip || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || port > 65535 {
        return Err(Error::invalid(format!("DNS server must be an IP address with an optional port: '{server}'.")));
    }
    Ok((host.to_owned(), port as u16))
}
