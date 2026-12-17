//! Where an HTTP client may connect: SSRF destination policies enforced right
//! before the socket dials each resolved IP address.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

use crate::Error;

/// Where a client may connect.
///
/// The transport checks every resolved [`IpAddr`] right before dialing a TCP
/// connection (including every redirect hop), not from a separate earlier DNS
/// lookup, so DNS rebinding cannot smuggle a disallowed address past the check.
///
/// PHP: `Utopia\Client\Destinations`.
pub trait Destinations: Send + Sync + fmt::Debug {
    /// Whether a connection to `address` may carry the request.
    fn allows(&self, address: IpAddr) -> bool;

    /// Whether the request may go through a proxy. Through a proxy the
    /// connected address is the proxy's, so policies that restrict addresses
    /// must return `false`.
    fn permits_proxy(&self) -> bool;
}

/// Every address is allowed, including private networks, loopback and proxies.
///
/// The default policy for clients talking to trusted internal services.
///
/// PHP: `Utopia\Client\Destinations\Anywhere`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Anywhere;

impl Destinations for Anywhere {
    fn allows(&self, _address: IpAddr) -> bool {
        true
    }

    fn permits_proxy(&self) -> bool {
        true
    }
}

/// An IPv4 or IPv6 address or CIDR range.
///
/// A single address is treated as `/32` (IPv4) or `/128` (IPv6), so every
/// spelling of an address (`::1`, `0:0:0:0:0:0:0:1`) is the same range.
///
/// PHP: `Utopia\Client\Destinations\IPRange`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpRange {
    network: IpAddr,
    prefix: u8,
}

impl IpRange {
    /// Parses an IP address or CIDR range (`10.0.0.0/8`, `::1`, `fc00::/7`).
    ///
    /// Fails with [`Error::InvalidRequest`] if the address is invalid or the
    /// prefix is missing after `/`, non-numeric, or out of bounds.
    pub fn parse(range: &str) -> Result<Self, Error> {
        let invalid = || Error::InvalidRequest(format!("Not an IP address or range: '{range}'."));
        let trimmed = range.trim();
        let (addr_str, prefix_str) = match trimmed.split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix)),
            None => (trimmed, None),
        };

        let network: IpAddr = addr_str.parse().map_err(|_| invalid())?;
        let bits: u8 = match network {
            IpAddr::V4(_) => 32,
            IpAddr::V6(_) => 128,
        };

        let prefix = match prefix_str {
            None => bits,
            Some(p) => {
                // "10.0.0.0/" or "10.0.0.0/x" must not read as /0, which would match everything.
                if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(invalid());
                }
                let parsed: u8 = p.parse().map_err(|_| invalid())?;
                if parsed > bits {
                    return Err(invalid());
                }
                parsed
            }
        };

        Ok(Self { network, prefix })
    }

    /// Creates an IPv4 range from a concrete IPv4 address and prefix length.
    ///
    /// Fails with [`Error::InvalidRequest`] if `prefix` exceeds `32`.
    pub fn new_v4(network: Ipv4Addr, prefix: u8) -> Result<Self, Error> {
        if prefix > 32 {
            return Err(Error::InvalidRequest(format!("Invalid IPv4 prefix length: {prefix} (expected 0..=32).")));
        }
        Ok(Self { network: IpAddr::V4(network), prefix })
    }

    /// Creates an IPv6 range from a concrete IPv6 address and prefix length.
    ///
    /// Fails with [`Error::InvalidRequest`] if `prefix` exceeds `128`.
    pub fn new_v6(network: Ipv6Addr, prefix: u8) -> Result<Self, Error> {
        if prefix > 128 {
            return Err(Error::InvalidRequest(format!("Invalid IPv6 prefix length: {prefix} (expected 0..=128).")));
        }
        Ok(Self { network: IpAddr::V6(network), prefix })
    }

    const fn v4(network: Ipv4Addr, prefix: u8) -> Self {
        assert!(prefix <= 32, "IPv4 prefix must be <= 32");
        Self { network: IpAddr::V4(network), prefix }
    }

    const fn v6(network: Ipv6Addr, prefix: u8) -> Self {
        assert!(prefix <= 128, "IPv6 prefix must be <= 128");
        Self { network: IpAddr::V6(network), prefix }
    }

    /// Whether `address` falls inside this range.
    ///
    /// IPv4 and IPv6 ranges never match each other (`::ffff:10.0.0.1` is IPv6,
    /// not inside `10.0.0.0/8`).
    pub const fn contains(&self, address: IpAddr) -> bool {
        match (self.network, address) {
            (IpAddr::V4(net), IpAddr::V4(addr)) => {
                if self.prefix == 0 {
                    return true;
                }
                let mask = u32::MAX << (32 - self.prefix);
                (u32::from_be_bytes(net.octets()) & mask) == (u32::from_be_bytes(addr.octets()) & mask)
            }
            (IpAddr::V6(net), IpAddr::V6(addr)) => {
                if self.prefix == 0 {
                    return true;
                }
                let mask = u128::MAX << (128 - self.prefix);
                (u128::from_be_bytes(net.octets()) & mask) == (u128::from_be_bytes(addr.octets()) & mask)
            }
            _ => false,
        }
    }
}

impl FromStr for IpRange {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Globally routable addresses only: never a private, loopback, link-local,
/// multicast, or otherwise reserved address (cloud metadata, host loopback,
/// internal networks, IPv4-mapped/translated/6to4 IPv6), unless one of the
/// explicitly allowed ranges admits it. For fetching user-supplied URLs.
///
/// PHP: `Utopia\Client\Destinations\PublicInternet`.
#[derive(Debug, Clone, Default)]
pub struct PublicInternet {
    also_allowed: Vec<IpRange>,
}

const RESERVED_V4: [IpRange; 14] = [
    IpRange::v4(Ipv4Addr::new(0, 0, 0, 0), 8),       // Unspecified / "this network"
    IpRange::v4(Ipv4Addr::new(10, 0, 0, 0), 8),      // Private (RFC 1918)
    IpRange::v4(Ipv4Addr::new(100, 64, 0, 0), 10),   // CGNAT (RFC 6598)
    IpRange::v4(Ipv4Addr::new(127, 0, 0, 0), 8),     // Loopback
    IpRange::v4(Ipv4Addr::new(169, 254, 0, 0), 16),  // Link-local / cloud metadata
    IpRange::v4(Ipv4Addr::new(172, 16, 0, 0), 12),   // Private (RFC 1918)
    IpRange::v4(Ipv4Addr::new(192, 0, 0, 0), 24),    // IETF protocol assignments
    IpRange::v4(Ipv4Addr::new(192, 0, 2, 0), 24),    // TEST-NET-1
    IpRange::v4(Ipv4Addr::new(192, 168, 0, 0), 16),  // Private (RFC 1918)
    IpRange::v4(Ipv4Addr::new(198, 18, 0, 0), 15),   // Benchmarking
    IpRange::v4(Ipv4Addr::new(198, 51, 100, 0), 24), // TEST-NET-2
    IpRange::v4(Ipv4Addr::new(203, 0, 113, 0), 24),  // TEST-NET-3
    IpRange::v4(Ipv4Addr::new(224, 0, 0, 0), 4),     // Multicast
    IpRange::v4(Ipv4Addr::new(240, 0, 0, 0), 4),     // Reserved + 255.255.255.255 broadcast
];

/// IANA IPv6 Global Unicast space (`2000::/3`, RFC 4291). Every IPv6 address
/// outside this range (loopback, link-local, deprecated site-local `fec0::/10`,
/// unique-local `fc00::/7`, multicast, IPv4-mapped/translated, NAT64, discard,
/// and unallocated ranges such as `4000::/2`) is non-global.
const GLOBAL_UNICAST_V6: IpRange = IpRange::v6(Ipv6Addr::new(0x2000, 0, 0, 0, 0, 0, 0, 0), 3);

/// Non-globally-routable special-purpose ranges carved out of `2000::/3`.
const RESERVED_GLOBAL_V6: [IpRange; 4] = [
    IpRange::v6(Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 23), // IETF protocol assignments (Teredo, benchmarking, ORCHID/ORCHIDv2)
    IpRange::v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 32), // Documentation (RFC 3849)
    IpRange::v6(Ipv6Addr::new(0x2002, 0, 0, 0, 0, 0, 0, 0), 16), // 6to4 (RFC 3056)
    IpRange::v6(Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 0), 20), // Documentation (RFC 9637)
];

impl PublicInternet {
    /// Only globally routable addresses are allowed.
    pub fn new() -> Self {
        Self { also_allowed: Vec::new() }
    }

    /// Globally routable addresses plus the private or reserved ranges in
    /// `also_allowed`.
    pub fn with_allowed(also_allowed: impl IntoIterator<Item = IpRange>) -> Self {
        Self { also_allowed: also_allowed.into_iter().collect() }
    }
}

impl Destinations for PublicInternet {
    fn allows(&self, address: IpAddr) -> bool {
        if self.also_allowed.iter().any(|range| range.contains(address)) {
            return true;
        }
        match address {
            IpAddr::V4(_) => !RESERVED_V4.iter().any(|range| range.contains(address)),
            IpAddr::V6(_) => {
                GLOBAL_UNICAST_V6.contains(address) && !RESERVED_GLOBAL_V6.iter().any(|range| range.contains(address))
            }
        }
    }

    fn permits_proxy(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ip_range_matches_and_rejects() {
        let range = IpRange::parse("10.0.0.0/8").unwrap();
        assert!(range.contains("10.0.0.0".parse().unwrap()));
        assert!(range.contains("10.255.255.255".parse().unwrap()));
        assert!(!range.contains("11.0.0.0".parse().unwrap()));
        assert!(!range.contains("::ffff:10.0.0.1".parse().unwrap()));

        let unaligned = IpRange::parse("172.16.0.0/12").unwrap();
        assert!(unaligned.contains("172.31.255.255".parse().unwrap()));
        assert!(!unaligned.contains("172.32.0.0".parse().unwrap()));

        let single = IpRange::parse("0:0:0:0:0:0:0:1").unwrap();
        assert!(single.contains("::1".parse().unwrap()));
        assert!(!single.contains("::2".parse().unwrap()));
    }

    #[test]
    fn ip_range_rejects_malformed_inputs() {
        for bad in ["10.0.0.0/", "10.0.0.0/foo", "10.0.0.0/33", "::/129", "10.0.0.0/-1", "example.com", ""] {
            assert!(IpRange::parse(bad).is_err(), "expected error for {bad:?}");
        }
        assert!(matches!(IpRange::new_v4(Ipv4Addr::new(10, 0, 0, 0), 33), Err(Error::InvalidRequest(_))));
        assert!(matches!(IpRange::new_v6(Ipv6Addr::LOCALHOST, 129), Err(Error::InvalidRequest(_))));
        assert!(IpRange::new_v4(Ipv4Addr::UNSPECIFIED, 0).unwrap().contains("1.2.3.4".parse().unwrap()));
        assert!(IpRange::new_v4(Ipv4Addr::LOCALHOST, 32).unwrap().contains("127.0.0.1".parse().unwrap()));
        assert!(IpRange::new_v6(Ipv6Addr::UNSPECIFIED, 0).unwrap().contains("::1".parse().unwrap()));
        assert!(IpRange::new_v6(Ipv6Addr::LOCALHOST, 128).unwrap().contains("::1".parse().unwrap()));
    }

    #[test]
    fn public_internet_blocks_reserved_and_allows_public() {
        let policy = PublicInternet::new();
        assert!(!policy.permits_proxy());

        for reserved in [
            "0.0.0.0",
            "10.0.0.1",
            "172.16.5.10",
            "192.168.1.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "198.18.0.1",
            "::1",
            "::",
            "fe80::1",
            "fec0::1",
            "fc00::1",
            "fd12:3456:789a::1",
            "ff02::1",
            "4000::1",
            "5f00::1",
            "8000::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::1",
            "100::1",
            "2002:7f00:1::",
            "2002:a9fe:a9fe::",
            "2001:0:1::1",
            "2001:2::1",
            "2001:20::1",
            "2001:db8::1",
            "3fff::1",
        ] {
            let ip: IpAddr = reserved.parse().unwrap();
            assert!(!policy.allows(ip), "expected {reserved} to be blocked");
        }

        for public in ["8.8.8.8", "1.1.1.1", "208.67.222.222", "2606:4700:4700::1111", "2001:4860:4860::8888"] {
            let ip: IpAddr = public.parse().unwrap();
            assert!(policy.allows(ip), "expected {public} to be allowed");
        }
    }

    #[test]
    fn public_internet_also_allowed_admits_only_specified_ranges() {
        let policy = PublicInternet::with_allowed([
            IpRange::parse("10.0.0.0/8").unwrap(),
            IpRange::parse("0:0:0:0:0:0:0:1").unwrap(),
        ]);

        assert!(policy.allows("10.1.2.3".parse().unwrap()));
        assert!(policy.allows("::1".parse().unwrap()));
        assert!(!policy.allows("127.0.0.1".parse().unwrap()));
        assert!(!policy.allows("192.168.1.1".parse().unwrap()));
    }
}
