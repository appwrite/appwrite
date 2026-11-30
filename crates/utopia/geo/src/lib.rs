//! Look up where an IP address is from in a local MaxMind DB (MMDB) file, such
//! as DB-IP's or MaxMind's GeoIP2 databases.
//!
//! [`Geo::open`] maps the file into memory, so a database larger than the
//! process's memory limit still opens and only the pages a lookup touches are
//! read. [`Geo::lookup`] returns a [`Location`] that borrows its strings from
//! the database, so a lookup allocates nothing beyond the subdivisions list.
//!
//! Every field of a [`Location`] is optional: a country-level database fills
//! the country and continent only, a city or enterprise database fills the
//! rest. Names are English.
//!
//! No PHP package: Appwrite reads these databases through the `appwrite/geo`
//! HTTP service today.

#![warn(missing_docs)]

use std::net::IpAddr;
use std::path::Path;

use maxminddb::{Mmap, Reader};
use serde::Deserialize;

pub use maxminddb::MaxMindDbError as Error;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

/// An open MMDB database.
pub struct Geo {
    reader: Reader<Mmap>,
}

impl Geo {
    /// Map the database at `path` into memory.
    ///
    /// # Safety
    ///
    /// Nothing may change or truncate the file while the `Geo` is open, or
    /// reading through the mapping is undefined behaviour. Ship a new database
    /// by writing a new file and opening that, as a read-only mount or an image
    /// layer does.
    pub unsafe fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        // SAFETY: the caller upholds the same contract `open_mmap` asks for.
        let reader = unsafe { Reader::open_mmap(path)? };
        Ok(Self { reader })
    }

    /// Where `ip` is from, or `None` when the database has no record for it.
    ///
    /// An IPv4 address is found in an IPv6 database through its IPv4 subtree.
    /// An IPv6 address in an IPv4-only database is an error.
    pub fn lookup(&self, ip: IpAddr) -> Result<Option<Location<'_>>, Error> {
        let Some(record) = self.reader.lookup(ip)?.decode::<Record>()? else {
            return Ok(None);
        };
        Ok(Some(Location {
            country_code: record.country.iso_code,
            continent_code: record.continent.code,
            city: record.city.names.en,
            subdivisions: record.subdivisions.into_iter().filter_map(|s| s.names.en).collect(),
            postal_code: record.postal.code,
            latitude: record.location.latitude,
            longitude: record.location.longitude,
            time_zone: record.location.time_zone,
            weather_code: record.location.weather_code,
            isp: record.traits.isp,
            autonomous_system_number: record.traits.autonomous_system_number,
            autonomous_system_organization: record.traits.autonomous_system_organization,
            connection_type: record.traits.connection_type,
            user_type: record.traits.user_type,
            organization: record.traits.organization,
        }))
    }
}

/// Where an IP address is from. The strings borrow from the [`Geo`] they came from.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Location<'a> {
    /// ISO 3166-1 alpha-2 country code, as the database stores it (upper case).
    pub country_code: Option<&'a str>,
    /// Two-letter continent code: `AF`, `AN`, `AS`, `EU`, `NA`, `OC` or `SA`.
    pub continent_code: Option<&'a str>,
    /// City name.
    pub city: Option<&'a str>,
    /// Region names, largest first: a state, then a county.
    pub subdivisions: Vec<&'a str>,
    /// Postal code.
    pub postal_code: Option<&'a str>,
    /// Latitude in degrees.
    pub latitude: Option<f64>,
    /// Longitude in degrees.
    pub longitude: Option<f64>,
    /// IANA time zone, such as `Europe/Berlin`.
    pub time_zone: Option<&'a str>,
    /// DB-IP's weather station code.
    pub weather_code: Option<&'a str>,
    /// Internet service provider.
    pub isp: Option<&'a str>,
    /// Autonomous system number.
    pub autonomous_system_number: Option<u32>,
    /// Organization that owns the autonomous system.
    pub autonomous_system_organization: Option<&'a str>,
    /// Connection type, such as `Cable/DSL` or `Corporate`.
    pub connection_type: Option<&'a str>,
    /// Who uses the network, such as `residential`, `business` or `hosting`.
    pub user_type: Option<&'a str>,
    /// Organization the address is assigned to.
    pub organization: Option<&'a str>,
}

// The MMDB record, in the GeoIP2 layout DB-IP also writes. Fields a database
// does not have decode as empty.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Record<'a> {
    #[serde(borrow)]
    continent: Coded<'a>,
    #[serde(borrow)]
    country: Coded<'a>,
    #[serde(borrow)]
    city: Coded<'a>,
    #[serde(borrow)]
    subdivisions: Vec<Coded<'a>>,
    #[serde(borrow)]
    postal: Coded<'a>,
    #[serde(borrow)]
    location: Place<'a>,
    #[serde(borrow)]
    traits: Traits<'a>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Coded<'a> {
    code: Option<&'a str>,
    iso_code: Option<&'a str>,
    #[serde(borrow)]
    names: Names<'a>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Names<'a> {
    en: Option<&'a str>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Place<'a> {
    latitude: Option<f64>,
    longitude: Option<f64>,
    time_zone: Option<&'a str>,
    weather_code: Option<&'a str>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Traits<'a> {
    isp: Option<&'a str>,
    autonomous_system_number: Option<u32>,
    autonomous_system_organization: Option<&'a str>,
    connection_type: Option<&'a str>,
    user_type: Option<&'a str>,
    organization: Option<&'a str>,
}
