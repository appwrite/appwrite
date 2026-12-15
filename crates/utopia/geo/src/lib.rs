//! IP geolocation.
//!
//! [`lookup`] answers the country and continent of an address from a database embedded in the
//! crate (DB-IP's IP to Country Lite, see [`ATTRIBUTION`]): no service, no file and no I/O.
//!
//! With the `client` feature, [`Client`] asks a geo service over HTTP instead, for a database too
//! large to embed (cities, ISPs, autonomous systems), and keeps what it finds in a bounded LRU
//! cache.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(feature = "client")]
mod client;
mod database;

#[cfg(feature = "client")]
pub use client::{
    Client, DEFAULT_CACHE_SIZE, DEFAULT_CONCURRENCY, DEFAULT_IDLE_TIMEOUT, DEFAULT_TIMEOUT, Error, Result,
};
pub use database::{ATTRIBUTION, Country, edition, lookup};

/// Geolocation metadata resolved for an IP address.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    /// Two-letter ISO 3166-1 alpha-2 country code (lowercased), when known.
    pub country_code: Option<String>,
    /// Two-letter continent code (for example `"EU"`), when known.
    pub continent_code: Option<String>,
    /// English city name, when known.
    pub city: Option<String>,
    /// Administrative subdivisions ordered largest to smallest (English name, falling back to ISO code).
    pub subdivisions: Vec<String>,
    /// Postal or ZIP code.
    pub postal_code: Option<String>,
    /// Latitude in decimal degrees.
    pub latitude: Option<f64>,
    /// Longitude in decimal degrees.
    pub longitude: Option<f64>,
    /// IANA time zone (for example `"Europe/Berlin"`).
    pub time_zone: Option<String>,
    /// Weather station code.
    pub weather_code: Option<String>,
    /// Internet service provider name.
    pub isp: Option<String>,
    /// Autonomous system number (for example `"3320"`).
    pub autonomous_system_number: Option<String>,
    /// Autonomous system organization name.
    pub autonomous_system_organization: Option<String>,
    /// Connection type (for example `"Cable/DSL"`).
    pub connection_type: Option<String>,
    /// Connection usage type (for example `"residential"`).
    pub connection_usage_type: Option<String>,
    /// Connection organization name.
    pub connection_organization: Option<String>,
}

impl Record {
    /// The record of `ip` in the embedded database: its country and continent, every other
    /// field unknown. `None` for an address no country is known for.
    pub fn lookup(ip: std::net::IpAddr) -> Option<Self> {
        lookup(ip).map(Self::from)
    }
}

impl From<Country> for Record {
    fn from(country: Country) -> Self {
        Self {
            country_code: Some(country.code.to_ascii_lowercase()),
            continent_code: Some(country.continent.to_owned()),
            ..Self::default()
        }
    }
}
