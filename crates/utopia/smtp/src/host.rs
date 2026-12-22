//! SSRF hostname and SMTP-host validation over `utopia-dns` and `utopia-client`, matching
//! `Appwrite\Network\Validator\PublicHostname` and `Appwrite\SMTP\Validator\Host`.

use std::collections::HashMap;
use std::net::IpAddr;

use utopia_client::{Destinations, PublicInternet};
pub use utopia_dns::lookup::{Lookup, Recursive as RecursiveLookup};

/// Validates hostnames and IP literals against a [`PublicInternet`] SSRF destination policy using
/// a [`utopia_dns::lookup::Lookup`] resolver (by default [`RecursiveLookup`], which queries
/// explicit upstream DNS servers over TCP and bypasses `/etc/hosts` and cluster search domains).
#[derive(Debug, Clone)]
pub struct PublicHostname<L = RecursiveLookup> {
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

/// Checks every server in a semicolon-separated SMTP host specification (`Appwrite\SMTP\Validator\Host`).
pub struct HostValidator<'a, L = RecursiveLookup> {
    hostname: &'a PublicHostname<L>,
}

impl<'a, L: Lookup> HostValidator<'a, L> {
    /// Creates an SMTP host validator backed by `hostname`.
    pub fn new(hostname: &'a PublicHostname<L>) -> Self {
        Self { hostname }
    }

    /// Validates all hosts without requiring DNS resolution to succeed yet (rejects empty specs,
    /// disallowed IP literals, and hostnames that resolve to any disallowed address).
    pub async fn validate_unresolved(&self, value: &str) -> std::result::Result<(), String> {
        for server in parse_servers(value)? {
            self.hostname.addresses(&server).await?;
        }
        Ok(())
    }

    /// Resolves every server in `value` to a checked [`IpAddr`] so callers can dial it directly
    /// without a TOCTOU re-resolution race.
    pub async fn addresses(&self, value: &str) -> std::result::Result<HashMap<String, IpAddr>, String> {
        let mut map = HashMap::new();
        for server in parse_servers(value)? {
            let ip = self.hostname.address(&server).await?;
            map.insert(server, ip);
        }
        Ok(map)
    }
}

/// Splits semicolon-separated SMTP server specs, stripping optional `ssl://`/`tls://` schemes and
/// `:port` suffixes.
pub fn parse_servers(value: &str) -> std::result::Result<Vec<String>, String> {
    let mut servers = Vec::new();
    for raw in value.split(';') {
        let mut entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        if entry.len() >= 6
            && (entry.as_bytes()[..6].eq_ignore_ascii_case(b"ssl://")
                || entry.as_bytes()[..6].eq_ignore_ascii_case(b"tls://"))
        {
            entry = &entry[6..];
        }
        if let Some(sep) = entry.rfind(':') {
            let port_part = &entry[sep + 1..];
            if !port_part.is_empty() && port_part.bytes().all(|b| b.is_ascii_digit()) {
                let name = &entry[..sep];
                if (name.starts_with('[') && name.ends_with(']')) || !name.contains(':') {
                    entry = name;
                }
            }
        }
        servers.push(entry.to_owned());
    }
    if servers.is_empty() {
        return Err("Hostname is empty.".to_owned());
    }
    Ok(servers)
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddr};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use utopia_dns::message::{Message, RCODE_NOERROR, Record};

    use super::*;

    async fn mock_dns_server(v4: Vec<&'static str>) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let v4 = v4.clone();
                tokio::spawn(async move {
                    let mut len_buf = [0u8; 2];
                    if stream.read_exact(&mut len_buf).await.is_err() {
                        return;
                    }
                    let req_len = u16::from_be_bytes(len_buf) as usize;
                    let mut req = vec![0u8; req_len];
                    if stream.read_exact(&mut req).await.is_err() {
                        return;
                    }
                    let query = Message::decode(&req).unwrap();
                    let question = &query.questions()[0];
                    let answers: Vec<Record> = if question.ty == Record::TYPE_A {
                        v4.iter()
                            .map(|ip| Record::new(question.name(), Record::TYPE_A).with_ttl(60).with_rdata(*ip))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let resp = Message::response(query.header(), RCODE_NOERROR)
                        .questions(query.questions().to_vec())
                        .answers(answers)
                        .build()
                        .unwrap()
                        .encode(None)
                        .unwrap();
                    let resp_len = (resp.len() as u16).to_be_bytes();
                    let _ = stream.write_all(&resp_len).await;
                    let _ = stream.write_all(&resp).await;
                });
            }
        });
        addr
    }

    #[test]
    fn parses_smtp_server_specs() {
        let servers =
            parse_servers("tls://smtp1.example.com:587; ssl://[2001:db8::1]:465 ; ::1 ; smtp2.example.com").unwrap();
        assert_eq!(servers, vec!["smtp1.example.com", "[2001:db8::1]", "::1", "smtp2.example.com"]);
        // Multibyte UTF-8 spanning byte index 6 must not panic.
        assert_eq!(parse_servers("abcdeé").unwrap(), vec!["abcdeé"]);
    }

    #[tokio::test]
    async fn blocks_private_ip_literal() {
        let public = PublicHostname::new(PublicInternet::new(), RecursiveLookup::new(&["127.0.0.1:1"]).unwrap());
        let validator = HostValidator::new(&public);
        let err = validator.validate_unresolved("10.0.0.1:25").await.unwrap_err();
        assert!(err.contains("private or reserved"));
    }

    #[tokio::test]
    async fn allows_public_ip_literal() {
        let public = PublicHostname::new(PublicInternet::new(), RecursiveLookup::new(&["127.0.0.1:1"]).unwrap());
        let validator = HostValidator::new(&public);
        assert!(validator.validate_unresolved("8.8.8.8:587").await.is_ok());
        let map = validator.addresses("8.8.8.8:587").await.unwrap();
        assert_eq!(map.get("8.8.8.8"), Some(&IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    }

    #[tokio::test]
    async fn resolves_public_hostname_and_rejects_mixed_private_record() {
        let public_dns = mock_dns_server(vec!["93.184.216.34"]).await;
        let public =
            PublicHostname::new(PublicInternet::new(), RecursiveLookup::new(&[public_dns.to_string()]).unwrap());
        let validator = HostValidator::new(&public);
        let map = validator.addresses("tls://smtp.example.com:587").await.unwrap();
        assert_eq!(map.get("smtp.example.com"), Some(&IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))));

        // If any resolved address is private, the entire hostname is refused.
        let mixed_dns = mock_dns_server(vec!["93.184.216.34", "10.0.0.5"]).await;
        let mixed = PublicHostname::new(PublicInternet::new(), RecursiveLookup::new(&[mixed_dns.to_string()]).unwrap());
        let err = HostValidator::new(&mixed).addresses("smtp.example.com").await.unwrap_err();
        assert!(err.contains("private or reserved"));
    }
}
