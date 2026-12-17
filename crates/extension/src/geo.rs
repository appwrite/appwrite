//! `Utopia\Geo\Database` over [`utopia_geo`]: the country and continent of an IP address, from the
//! database embedded in the crate. The class holds nothing: its methods are static and read the
//! library's own read-only pages, which every process that loads the extension shares.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use crate::libraries::Library;
use crate::string::PhpString;

/// `geo`: `Utopia\Geo\Database`.
pub const LIBRARY: Library = Library { name: "geo", classes: |module| module.class::<Database>(), ..Library::NONE };

/// `Utopia\Geo\Database`.
#[php_class]
#[php(name = "Utopia\\Geo\\Database")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NoDynamicProperties).union(ClassFlags::NotSerializable))]
pub struct Database;

#[php_impl]
impl Database {
    /// `lookup(string $ip): ?array`: `countryCode` and `continentCode` of `$ip`, or `null` for
    /// an address no country is known for and for a string that is not an IP address.
    pub fn lookup(ip: PhpString<'_>) -> PhpResult<Option<ZBox<ZendHashTable>>> {
        let address = std::str::from_utf8(ip.bytes()).ok().and_then(|ip| ip.parse().ok());
        let Some(country) = address.and_then(utopia_geo::lookup) else {
            return Ok(None);
        };
        let mut record = ZendHashTable::with_capacity(2);
        record.insert("countryCode", country.code)?;
        record.insert("continentCode", country.continent)?;
        Ok(Some(record))
    }

    /// `edition(): string`: the month of the embedded database, as `2026-12`.
    pub fn edition() -> &'static str {
        utopia_geo::edition()
    }

    /// `attribution(): string`: the credit the database's licence asks for.
    pub fn attribution() -> &'static str {
        utopia_geo::ATTRIBUTION
    }
}
