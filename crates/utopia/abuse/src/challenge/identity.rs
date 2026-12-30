//! [`Identity`]: the coarse client identity tokens are bound to.

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// The coarse client identity challenge tokens are bound to: an IP prefix
/// and a User-Agent hash. Coarse on purpose: an IP can drift between issue
/// and verify (CGNAT, Wi-Fi to cellular), and a prefix tolerates that while
/// still making a credential copied to another network fail.
///
/// PHP: `Utopia\Abuse\Challenge\Identity`.
///
/// ```
/// use utopia_abuse::Identity;
///
/// let identity = Identity::new(24, 48)?;
/// assert_eq!(identity.ip_prefix(b"203.0.113.45")?, b"203.0.113.0/24");
/// assert_eq!(identity.ip_prefix(b"2001:db8:abcd:1234::1")?, b"2001:db8:abcd::/48");
/// assert_eq!(identity.user_agent_hash(b"Mozilla/5.0").len(), 64);
/// # Ok::<(), utopia_abuse::Error>(())
/// ```
///
/// ```php
/// use Utopia\Abuse\Challenge\Identity;
///
/// $identity = new Identity(24, 48);
/// echo $identity->ipPrefix('203.0.113.45'), "\n";           // 203.0.113.0/24
/// echo $identity->ipPrefix('2001:db8:abcd:1234::1'), "\n";  // 2001:db8:abcd::/48
/// echo strlen($identity->userAgentHash('Mozilla/5.0')), "\n"; // 64
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    ipv4_bits: i64,
    ipv6_bits: i64,
}

impl Identity {
    /// The IPv4 prefix length PHP defaults to.
    pub const DEFAULT_IPV4_BITS: i64 = 24;

    /// The IPv6 prefix length PHP defaults to.
    pub const DEFAULT_IPV6_BITS: i64 = 48;

    /// An identity keeping `ipv4_bits` (0 to 32) of an IPv4 address and
    /// `ipv6_bits` (0 to 128) of an IPv6 one.
    ///
    /// Fails with [`Error::InvalidArgument`] outside those ranges (`ipv4Bits
    /// must be between 0 and 32`, `ipv6Bits must be between 0 and 128`).
    ///
    /// PHP: `new Identity($ipv4Bits = 24, $ipv6Bits = 48)`.
    pub fn new(ipv4_bits: i64, ipv6_bits: i64) -> Result<Self> {
        if !(0..=32).contains(&ipv4_bits) {
            return Err(Error::InvalidArgument("ipv4Bits must be between 0 and 32".into()));
        }
        if !(0..=128).contains(&ipv6_bits) {
            return Err(Error::InvalidArgument("ipv6Bits must be between 0 and 128".into()));
        }
        Ok(Identity { ipv4_bits, ipv6_bits })
    }

    /// The network `ip` belongs to, in CIDR form, such as `203.0.113.0/24`.
    /// Surrounding whitespace is trimmed; an empty value stays empty, and a
    /// value that is not an address is returned as given (trimmed), so
    /// malformed input does not collapse everyone into one prefix.
    ///
    /// Fails with [`Error::Value`] when `ip` contains a NUL byte, as
    /// `inet_pton()` does.
    ///
    /// PHP: `ipPrefix($ip)`.
    pub fn ip_prefix(&self, ip: &[u8]) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(48);
        self.write_prefix(ip, &mut out, php_std::net::inet_ntop)?;
        Ok(out)
    }

    /// Append the prefix to a reusable buffer. PHP formats IPv4-compatible
    /// IPv6 addresses according to the host libc, so accept its formatter.
    pub fn write_prefix(
        &self,
        ip: &[u8],
        out: &mut Vec<u8>,
        format_ipv6: impl FnOnce(&[u8]) -> Option<String>,
    ) -> Result<()> {
        use php_std::net::PackedAddr;
        use std::io::Write;

        let ip = php_std::string::trim(ip, php_std::string::TRIM_CHARACTERS);
        let packed = php_std::net::inet_pton(ip).map_err(|e| Error::Value(e.to_string()))?;
        match packed {
            None => out.extend_from_slice(ip),
            Some(PackedAddr::V4(bytes)) => {
                let mask = u32::MAX.checked_shl((32 - self.ipv4_bits) as u32).unwrap_or(0);
                let address = std::net::Ipv4Addr::from(u32::from_be_bytes(bytes) & mask);
                write!(out, "{address}/{}", self.ipv4_bits).expect("writing to a Vec");
            }
            Some(PackedAddr::V6(bytes)) => {
                let mask = u128::MAX.checked_shl((128 - self.ipv6_bits) as u32).unwrap_or(0);
                let masked = (u128::from_be_bytes(bytes) & mask).to_be_bytes();
                let text = format_ipv6(&masked);
                out.extend_from_slice(text.as_ref().map_or(ip, String::as_bytes));
                write!(out, "/{}", self.ipv6_bits).expect("writing to a Vec");
            }
        }
        Ok(())
    }

    /// The SHA-256 of the User-Agent, in hex, so a credential minted for one
    /// User-Agent fails under another.
    ///
    /// PHP: `userAgentHash($userAgent)`.
    pub fn user_agent_hash(&self, user_agent: &[u8]) -> String {
        String::from_utf8(self.user_agent_hex(user_agent).to_vec()).expect("hexadecimal ASCII")
    }

    /// Write the same SHA-256 hex digits without allocating a Rust string.
    pub fn user_agent_hex(&self, user_agent: &[u8]) -> [u8; 64] {
        let mut hex = [0; 64];
        hex::encode_to_slice(Sha256::digest(user_agent), &mut hex).expect("64 hex digits");
        hex
    }
}

impl Default for Identity {
    /// `/24` for IPv4 and `/48` for IPv6.
    ///
    /// PHP: `new Identity()`.
    fn default() -> Self {
        Identity { ipv4_bits: Self::DEFAULT_IPV4_BITS, ipv6_bits: Self::DEFAULT_IPV6_BITS }
    }
}
