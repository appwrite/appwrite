use std::net::IpAddr;
use std::path::PathBuf;

use serde_json::{Value, json};
use utopia_geo::{Geo, Location};

// A DB-IP enterprise record, as dbip-full writes it.
fn full() -> Value {
    json!({
        "city": {"names": {"en": "Sydney", "de": "Sydney"}},
        "continent": {"code": "OC", "names": {"en": "Oceania"}},
        "country": {"iso_code": "AU", "is_in_european_union": false, "names": {"en": "Australia"}},
        "location": {"latitude": -33.8688, "longitude": 151.209, "time_zone": "Australia/Sydney", "weather_code": "ASXX0112"},
        "postal": {"code": "2000"},
        "subdivisions": [{"names": {"en": "New South Wales"}}, {"names": {"en": "Sydney"}}],
        "traits": {
            "autonomous_system_number": 13335,
            "autonomous_system_organization": "Cloudflare, Inc.",
            "connection_type": "Corporate",
            "isp": "Cloudflare",
            "organization": "APNIC Research and Development",
            "user_type": "hosting"
        }
    })
}

// A DB-IP country lite record.
fn lite() -> Value {
    json!({
        "continent": {"code": "EU", "names": {"en": "Europe"}},
        "country": {"iso_code": "DE", "names": {"en": "Germany"}}
    })
}

fn database(name: &str, networks: &[(&str, u8, Value)]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("utopia-geo-{}-{name}.mmdb", std::process::id()));
    std::fs::write(&path, mmdb::write(networks)).unwrap();
    path
}

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap()
}

#[test]
fn an_enterprise_record_fills_every_field() {
    let geo = unsafe { Geo::open(database("full", &[("1.1.1.0", 24, full())])) }.unwrap();

    assert_eq!(
        geo.lookup(ip("1.1.1.1")).unwrap(),
        Some(Location {
            country_code: Some("AU"),
            continent_code: Some("OC"),
            city: Some("Sydney"),
            subdivisions: vec!["New South Wales", "Sydney"],
            postal_code: Some("2000"),
            latitude: Some(-33.8688),
            longitude: Some(151.209),
            time_zone: Some("Australia/Sydney"),
            weather_code: Some("ASXX0112"),
            isp: Some("Cloudflare"),
            autonomous_system_number: Some(13335),
            autonomous_system_organization: Some("Cloudflare, Inc."),
            connection_type: Some("Corporate"),
            user_type: Some("hosting"),
            organization: Some("APNIC Research and Development"),
        })
    );
}

#[test]
fn a_country_record_fills_the_country_only() {
    let geo = unsafe { Geo::open(database("lite", &[("2001:db8::", 32, lite())])) }.unwrap();

    assert_eq!(
        geo.lookup(ip("2001:db8::1")).unwrap(),
        Some(Location { country_code: Some("DE"), continent_code: Some("EU"), ..Location::default() })
    );
}

#[test]
fn an_address_outside_every_network_has_no_location() {
    let geo = unsafe { Geo::open(database("miss", &[("1.1.1.0", 24, full()), ("2001:db8::", 32, lite())])) }.unwrap();

    assert_eq!(geo.lookup(ip("1.1.2.1")).unwrap(), None);
    assert_eq!(geo.lookup(ip("2001:db9::1")).unwrap(), None);
    assert!(geo.lookup(ip("1.1.1.255")).unwrap().is_some());
}

#[test]
fn a_missing_file_is_an_error() {
    assert!(unsafe { Geo::open(std::env::temp_dir().join("utopia-geo-absent.mmdb")) }.is_err());
}

// Just enough of an MMDB writer for the tests: an IPv6 tree with 32-bit records
// and the data types a GeoIP2 record uses. https://maxmind.github.io/MaxMind-DB/
mod mmdb {
    use std::net::IpAddr;

    use serde_json::{Value, json};

    pub fn write(networks: &[(&str, u8, Value)]) -> Vec<u8> {
        let mut data = Vec::new();
        let mut tree: Vec<[Record; 2]> = vec![[Record::Empty; 2]];
        for (address, prefix, value) in networks {
            let offset = data.len();
            encode(value, &mut data);
            let (bits, prefix) = match address.parse::<IpAddr>().unwrap() {
                // IPv4 lives under ::/96.
                IpAddr::V4(v4) => (u128::from(u32::from(v4)), u32::from(*prefix) + 96),
                IpAddr::V6(v6) => (u128::from(v6), u32::from(*prefix)),
            };
            let mut node = 0;
            for depth in 0..prefix {
                let side = ((bits >> (127 - depth)) & 1) as usize;
                if depth + 1 == prefix {
                    tree[node][side] = Record::Data(offset);
                } else if let Record::Node(next) = tree[node][side] {
                    node = next;
                } else {
                    tree.push([Record::Empty; 2]);
                    tree[node][side] = Record::Node(tree.len() - 1);
                    node = tree.len() - 1;
                }
            }
        }

        let count = tree.len();
        let mut file = Vec::new();
        for records in &tree {
            for record in records {
                let value = match *record {
                    Record::Node(n) => n,
                    Record::Empty => count,
                    Record::Data(offset) => count + 16 + offset,
                };
                file.extend_from_slice(&(value as u32).to_be_bytes());
            }
        }
        file.extend_from_slice(&[0; 16]);
        file.extend_from_slice(&data);
        file.extend_from_slice(b"\xAB\xCD\xEFMaxMind.com");
        // The metadata decoder wants each integer at its own width.
        control(7, 9, &mut file);
        for (key, kind, width, value) in [
            ("node_count", 6, 4, count as u64),
            ("record_size", 5, 2, 32),
            ("ip_version", 5, 2, 6),
            ("binary_format_major_version", 5, 2, 2),
            ("binary_format_minor_version", 5, 2, 0),
            ("build_epoch", 9, 8, 0),
        ] {
            encode(&json!(key), &mut file);
            control(kind, width, &mut file);
            file.extend_from_slice(&value.to_be_bytes()[8 - width..]);
        }
        for (key, value) in [
            ("database_type", json!("utopia-geo-test")),
            ("languages", json!(["en"])),
            ("description", json!({"en": "utopia-geo test database"})),
        ] {
            encode(&json!(key), &mut file);
            encode(&value, &mut file);
        }
        file
    }

    #[derive(Clone, Copy)]
    enum Record {
        Empty,
        Node(usize),
        Data(usize),
    }

    fn encode(value: &Value, out: &mut Vec<u8>) {
        match value {
            Value::String(s) => {
                control(2, s.len(), out);
                out.extend_from_slice(s.as_bytes());
            }
            Value::Number(n) if n.is_u64() => {
                control(6, 4, out);
                out.extend_from_slice(&(n.as_u64().unwrap() as u32).to_be_bytes());
            }
            Value::Number(n) => {
                control(3, 8, out);
                out.extend_from_slice(&n.as_f64().unwrap().to_be_bytes());
            }
            Value::Bool(b) => control(14, usize::from(*b), out),
            Value::Array(items) => {
                control(11, items.len(), out);
                items.iter().for_each(|item| encode(item, out));
            }
            Value::Object(map) => {
                control(7, map.len(), out);
                for (key, item) in map {
                    encode(&Value::String(key.clone()), out);
                    encode(item, out);
                }
            }
            Value::Null => unreachable!("MMDB has no null"),
        }
    }

    // The control byte: type in the top three bits (0 and a second byte for the
    // extended types), size in the bottom five (29 and a byte for 29 to 284).
    fn control(kind: u8, size: usize, out: &mut Vec<u8>) {
        assert!(size < 285, "the test records are small");
        let short = size.min(29) as u8;
        if kind > 7 {
            out.extend_from_slice(&[short, kind - 7]);
        } else {
            out.push(kind << 5 | short);
        }
        if size >= 29 {
            out.push((size - 29) as u8);
        }
    }
}
