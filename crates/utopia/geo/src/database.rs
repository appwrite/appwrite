//! The embedded database: `data/country.bin`, written by `data/export.rs`.
//!
//! Every integer is big-endian, so the starts of a table order as their bytes do:
//!
//! ```text
//! "UGEO" 0x01                    magic and layout version
//! edition                        7 bytes, as "2026-12"
//! countries: u16                 then, per country, its code and its continent's (2 bytes each)
//! IPv4 table                     starts of 4 bytes
//! IPv6 table                     starts of 8 bytes: the upper half of the address
//! IPv6 table inside a /64        starts of 16 bytes
//! ```
//!
//! A table is its number of ranges (`u32`), the start of each in ascending order, then the
//! country index of each. Its first range starts at the family's first address and each range
//! ends where the next starts, so the range of an address is the last one that starts at or
//! before it. Country index `0` is an address no country is known for, and `n` is the `n`th
//! country. In the IPv6 table, index `255` marks a /64 that a range starts inside: the last
//! table holds the ranges of those, by their full start.

use std::net::IpAddr;
use std::sync::LazyLock;

/// The credit DB-IP's licence (CC BY 4.0) asks of whoever shows or uses what [`lookup`] answers.
pub const ATTRIBUTION: &str = "IP Geolocation by DB-IP (https://db-ip.com)";

/// The country index that sends an IPv6 lookup to the table of ranges inside a /64.
const DETAIL: u8 = 255;

static BYTES: &[u8] = include_bytes!("../data/country.bin");

static DATABASE: LazyLock<Database> =
    LazyLock::new(|| Database::parse(BYTES).expect("data/country.bin is written by data/export.rs"));

/// Where an address is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Country {
    /// Its ISO 3166-1 alpha-2 country code, in upper case (`"DE"`).
    pub code: &'static str,
    /// The code of the country's continent: `AF`, `AN`, `AS`, `EU`, `NA`, `OC` or `SA`.
    pub continent: &'static str,
}

/// The country of `ip`, or `None` for an address no country is known for: a private, reserved
/// or unallocated one. An IPv4-mapped IPv6 address (`::ffff:192.0.2.1`) is looked up as IPv4.
pub fn lookup(ip: IpAddr) -> Option<Country> {
    DATABASE.lookup(ip)
}

/// The month of the embedded database, as `"2026-12"`.
pub fn edition() -> &'static str {
    DATABASE.edition
}

/// The ranges of one address family: the start of each, `width` bytes wide, and its country.
struct Table {
    starts: &'static [u8],
    countries: &'static [u8],
    width: usize,
}

impl Table {
    /// The country index of the last range that starts at or before `address`.
    fn find(&self, address: &[u8]) -> Option<u8> {
        let (mut low, mut high) = (0, self.countries.len());
        while low < high {
            let middle = low + (high - low) / 2;
            if &self.starts[middle * self.width..(middle + 1) * self.width] <= address {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        self.countries.get(low.checked_sub(1)?).copied()
    }
}

struct Database {
    edition: &'static str,
    /// Each country's code, then its continent's.
    countries: &'static [u8],
    v4: Table,
    v6: Table,
    detail: Table,
}

impl Database {
    fn parse(bytes: &'static [u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(b"UGEO\x01")?;
        let mut take = |length: usize| {
            let (taken, left) = rest.split_at_checked(length)?;
            rest = left;
            Some(taken)
        };
        let edition = std::str::from_utf8(take(7)?).ok()?;
        let count = u16::from_be_bytes(take(2)?.try_into().ok()?);
        let countries = take(usize::from(count) * 4)?;
        let mut table = |width: usize| {
            let count = u32::from_be_bytes(take(4)?.try_into().ok()?) as usize;
            Some(Table { starts: take(count * width)?, countries: take(count)?, width })
        };
        let (v4, v6, detail) = (table(4)?, table(8)?, table(16)?);
        (rest.is_empty() && countries.is_ascii()).then_some(Self { edition, countries, v4, v6, detail })
    }

    fn lookup(&self, ip: IpAddr) -> Option<Country> {
        let index = match ip {
            IpAddr::V4(ip) => self.v4.find(&ip.octets())?,
            IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
                Some(ip) => self.v4.find(&ip.octets())?,
                None => match self.v6.find(&ip.octets()[..8])? {
                    DETAIL => self.detail.find(&ip.octets())?,
                    index => index,
                },
            },
        };
        self.country(index)
    }

    /// The `index`th country, counting from 1.
    fn country(&self, index: u8) -> Option<Country> {
        let offset = usize::from(index).checked_sub(1)? * 4;
        let entry = std::str::from_utf8(self.countries.get(offset..offset + 4)?).ok()?;
        let (code, continent) = entry.split_at(2);
        Some(Country { code, continent })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn country(ip: &str) -> Option<(&'static str, &'static str)> {
        lookup(ip.parse().unwrap()).map(|country| (country.code, country.continent))
    }

    #[test]
    fn an_address_has_its_country_and_continent() {
        assert_eq!(country("8.8.8.8"), Some(("US", "NA")));
        assert_eq!(country("1.0.0.1"), Some(("AU", "OC")));
        assert_eq!(country("2a00:1450:4001:800::200e").map(|(_, continent)| continent), Some("EU"));
        assert!(country("2001:4860:4860::8888").is_some());
    }

    #[test]
    fn an_ipv4_mapped_address_is_looked_up_as_ipv4() {
        assert_eq!(country("::ffff:8.8.8.8"), country("8.8.8.8"));
        assert_eq!(country("::ffff:10.0.0.1"), None);
    }

    #[test]
    fn an_address_without_a_country_is_unknown() {
        for ip in ["0.0.0.0", "10.0.0.1", "127.0.0.1", "192.0.2.1", "192.168.1.1", "255.255.255.255"] {
            assert_eq!(country(ip), None, "{ip}");
        }
        for ip in ["::", "::1", "fe80::1", "2001:db8::1"] {
            assert_eq!(country(ip), None, "{ip}");
        }
    }

    #[test]
    fn the_edition_is_a_month() {
        let (year, month) = edition().split_once('-').unwrap();
        assert!(year.parse::<u16>().unwrap() >= 2026);
        assert!((1..=12).contains(&month.parse::<u8>().unwrap()));
    }

    /// What `data/export.rs` promises of a table, which [`Table::find`] relies on.
    #[test]
    fn the_embedded_tables_are_well_formed() {
        let database = Database::parse(BYTES).unwrap();
        let countries = database.countries.len() / 4;
        assert!(countries > 200 && countries < usize::from(DETAIL));
        for index in 1..=countries {
            let country = database.country(index as u8).unwrap();
            assert!(country.code.bytes().all(|byte| byte.is_ascii_uppercase()), "{country:?}");
            assert!(["AF", "AN", "AS", "EU", "NA", "OC", "SA"].contains(&country.continent), "{country:?}");
        }

        for (table, whole) in [(&database.v4, true), (&database.v6, true), (&database.detail, false)] {
            let marker = table.width == 8;
            let starts: Vec<&[u8]> = table.starts.chunks(table.width).collect();
            assert_eq!(starts.len(), table.countries.len());
            // The detail table covers only the marked /64s, so it starts at the first of them.
            assert_eq!(starts[0].iter().all(|byte| *byte == 0), whole);
            assert!(starts.windows(2).all(|pair| pair[0] < pair[1]));
            for index in table.countries {
                assert!(usize::from(*index) <= countries || (marker && *index == DETAIL), "{index}");
            }
        }

        // A marked /64 has its ranges in the detail table, the first at its own first address,
        // and the /64 after it has an entry of its own.
        let wide: Vec<&[u8]> = database.v6.starts.chunks(8).collect();
        for (position, index) in database.v6.countries.iter().enumerate() {
            if *index != DETAIL {
                continue;
            }
            let block = u64::from_be_bytes(wide[position].try_into().unwrap());
            let first = (u128::from(block) << 64).to_be_bytes();
            assert!(database.detail.starts.chunks(16).any(|start| start == first), "{block:x}");
            if let Some(next) = wide.get(position + 1) {
                assert_eq!(u64::from_be_bytes((*next).try_into().unwrap()), block + 1);
            }
        }
        for start in database.detail.starts.chunks(16) {
            assert_eq!(database.v6.find(&start[..8]), Some(DETAIL));
        }
    }
}
