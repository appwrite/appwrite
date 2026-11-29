An MMDB file maps IP networks to records about where they are. DB-IP and MaxMind publish them, from a free country-level file of a few megabytes to commercial files over a gigabyte with city, coordinates and network owner. This crate reads one from local disk, so a lookup takes about a microsecond instead of a network round trip. This guide covers the common tasks.

## Look up an address

Open the file once at startup and keep the `Geo` for the life of the process. Opening is `unsafe` because the file is mapped, not read: nothing may change it while it is open (see the last section). A lookup returns `None` when no network in the file contains the address, which is normal for private and reserved ranges.

```no_run
use utopia_geo::Geo;

let geo = unsafe { Geo::open("/usr/share/dbip/dbip-country-lite.mmdb") }?;

match geo.lookup("81.2.69.142".parse()?)? {
    Some(location) => println!("{:?}", location.country_code), // Some("GB")
    None => println!("unknown"),
}
assert_eq!(geo.lookup("10.0.0.1".parse()?)?, None);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Read what the database knows

Every field is optional, because databases carry different detail. A country-level file fills `country_code` and `continent_code`. A city or enterprise file also fills the city, regions, coordinates, time zone and network fields.

```no_run
use utopia_geo::Geo;

let geo = unsafe { Geo::open("/usr/share/dbip/dbip-full.mmdb") }?;

if let Some(location) = geo.lookup("8.8.8.8".parse()?)? {
    let place = [location.city.unwrap_or_default(), location.country_code.unwrap_or_default()];
    println!("{}", place.join(", "));                    // Mountain View, US
    println!("{}", location.subdivisions.join(" / "));   // California / Santa Clara
    println!("{:?}", location.autonomous_system_number); // Some(15169)
    println!("{:?}", location.user_type);                // Some("hosting")
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Prefer a detailed database, fall back to a basic one

Open both and ask the detailed one first. Its file may be absent where it is not licensed, so treat it as optional.

```no_run
use std::net::IpAddr;

use utopia_geo::{Geo, Location};

let detailed = unsafe { Geo::open("/usr/share/dbip/dbip-full.mmdb") }.ok();
let basic = unsafe { Geo::open("/usr/share/dbip/dbip-country-lite.mmdb") }?;

let locate = |ip: IpAddr| -> Option<Location<'_>> {
    detailed
        .as_ref()
        .and_then(|geo| geo.lookup(ip).ok().flatten())
        .or_else(|| basic.lookup(ip).ok().flatten())
};
println!("{:?}", locate("1.1.1.1".parse()?));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Replace the database

The file is mapped into memory, not read, so changing it while a `Geo` has it open is undefined behaviour. That is the promise each `unsafe` block around `Geo::open` makes. Write the new file under a new name, open it, and swap the `Geo`. Images and read-only volumes already work this way.
