//! Writes `data/country.bin`, the database the crate embeds, from DB-IP's "IP to Country Lite"
//! CSV (`start,end,country` per line, <https://db-ip.com/db/download/ip-to-country-lite>) and
//! `data/continents.txt` (`<country> <continent>` per line):
//!
//! ```sh
//! curl -O https://download.db-ip.com/free/dbip-country-lite-2026-12.csv.gz
//! gunzip dbip-country-lite-2026-12.csv.gz
//! cargo run -p utopia-geo --example export -- dbip-country-lite-2026-12.csv 2026-12
//! ```
//!
//! The layout is described in `src/database.rs`, which reads it.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::Path;
use std::{env, fs, process};

/// The country index of an address no country is known for (`ZZ` in the CSV).
const UNKNOWN: u8 = 0;
/// The country index that sends an IPv6 lookup to the full-width table.
const DETAIL: u8 = 255;

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [csv, edition] = arguments.as_slice() else {
        fail("usage: export <dbip-country-lite.csv> <edition, as YYYY-MM>");
    };
    if edition.len() != 7 || !edition.is_ascii() {
        fail("the edition is a year and a month, as 2026-12");
    }
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");

    let continents: BTreeMap<String, String> = read(&data.join("continents.txt"))
        .lines()
        .map(|line| match line.split_once(' ') {
            Some((country, continent)) if country.len() == 2 && continent.len() == 2 => {
                (country.to_owned(), continent.to_owned())
            }
            _ => fail(&format!("continents.txt: cannot read {line:?}")),
        })
        .collect();
    // Index 0 is the unknown country, so the countries count from 1.
    let index = |country: &str| -> u8 {
        if country == "ZZ" {
            return UNKNOWN;
        }
        match continents.keys().position(|known| known == country) {
            Some(position) if position + 1 < usize::from(DETAIL) => (position + 1) as u8,
            Some(_) => fail("more countries than one byte indexes"),
            None => fail(&format!("{country} has no continent in data/continents.txt")),
        }
    };

    // Where each range starts and the country it belongs to. The ranges of a family follow one
    // another without a gap, from its first address to its last, so the ends are not kept.
    let mut v4: Vec<(u32, u8)> = Vec::new();
    let mut v6: Vec<(u128, u8)> = Vec::new();
    let (mut next4, mut next6) = (Some(0u32), Some(0u128));
    for line in read(Path::new(csv)).lines() {
        let fields: Vec<&str> = line.split(',').collect();
        let [start, end, country] = fields.as_slice() else { fail(&format!("cannot read {line:?}")) };
        let country = index(country);
        match (start.parse(), end.parse()) {
            (Ok(IpAddr::V4(start)), Ok(IpAddr::V4(end))) => {
                let (start, end) = (u32::from(start), u32::from(end));
                if next4 != Some(start) || end < start {
                    fail(&format!("{line:?} does not follow the range before it"));
                }
                next4 = end.checked_add(1);
                if v4.last().is_none_or(|(_, last)| *last != country) {
                    v4.push((start, country));
                }
            }
            (Ok(IpAddr::V6(start)), Ok(IpAddr::V6(end))) => {
                let (start, end) = (u128::from(start), u128::from(end));
                if next6 != Some(start) || end < start {
                    fail(&format!("{line:?} does not follow the range before it"));
                }
                next6 = end.checked_add(1);
                if v6.last().is_none_or(|(_, last)| *last != country) {
                    v6.push((start, country));
                }
            }
            _ => fail(&format!("cannot read {line:?}")),
        }
    }
    if next4.is_some() || next6.is_some() {
        fail("the ranges stop before the last address");
    }

    // Nearly every IPv6 range starts on a /64, so the table holds the upper half of each start.
    // A /64 that a range starts inside is marked DETAIL there, and the full-width table holds
    // every start in it, the /64's own first address included. The /64 after it gets an entry of
    // its own, so a lookup that lands on DETAIL is always inside the marked /64.
    let mut wide: Vec<(u64, u8)> = Vec::new();
    let mut detail: Vec<(u128, u8)> = Vec::new();
    for (position, &(start, country)) in v6.iter().enumerate() {
        let block = (start >> 64) as u64;
        let first = u128::from(block) << 64;
        if start == first {
            wide.push((block, country));
        } else {
            match wide.last_mut() {
                Some((last, marked)) if *last == block => {
                    if *marked != DETAIL {
                        detail.push((first, *marked));
                        *marked = DETAIL;
                    }
                }
                _ => {
                    wide.push((block, DETAIL));
                    detail.push((first, v6[position - 1].1));
                }
            }
            detail.push((start, country));
        }
        let next = v6.get(position + 1).map(|(next, _)| *next);
        let marked = wide.last().is_some_and(|(_, marked)| *marked == DETAIL);
        if marked && block != u64::MAX && next.is_none_or(|next| next > first + (1 << 64)) {
            wide.push((block + 1, country));
        }
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"UGEO\x01");
    out.extend_from_slice(edition.as_bytes());
    out.extend_from_slice(&(continents.len() as u16).to_be_bytes());
    for (country, continent) in &continents {
        out.extend_from_slice(country.as_bytes());
        out.extend_from_slice(continent.as_bytes());
    }
    table(&mut out, &v4, |start| start.to_be_bytes().to_vec());
    table(&mut out, &wide, |start| start.to_be_bytes().to_vec());
    table(&mut out, &detail, |start| start.to_be_bytes().to_vec());

    let target = data.join("country.bin");
    fs::write(&target, &out).unwrap_or_else(|error| fail(&format!("{}: {error}", target.display())));
    eprintln!(
        "{}: {} bytes, {} countries, {} IPv4 ranges, {} IPv6 ranges ({} inside a /64)",
        target.display(),
        out.len(),
        continents.len(),
        v4.len(),
        wide.len(),
        detail.len()
    );
}

/// A table: how many ranges it has, the start of each, then the country index of each.
fn table<T: Copy>(out: &mut Vec<u8>, ranges: &[(T, u8)], bytes: impl Fn(T) -> Vec<u8>) {
    out.extend_from_slice(&(ranges.len() as u32).to_be_bytes());
    for (start, _) in ranges {
        out.extend_from_slice(&bytes(*start));
    }
    out.extend(ranges.iter().map(|(_, country)| *country));
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| fail(&format!("{}: {error}", path.display())))
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    process::exit(1);
}
