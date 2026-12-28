//! Looking a query up in a zone: exact names, wildcards, `CNAME`s,
//! delegations and negative answers.

use std::cell::RefCell;

use php_std::random::Mt19937;

use super::Zone;
use crate::Error;
use crate::message::{Message, RCODE_FORMERR, RCODE_NOERROR, RCODE_NXDOMAIN, Record};

thread_local! {
    static RNG: RefCell<Mt19937> = RefCell::new(Mt19937::from_entropy());
}

/// Answers `query` from `zone`, shuffling multi-record answers with a
/// generator seeded from the operating system.
///
/// See [`lookup_with`].
///
/// PHP: `Zone\Resolver::lookup()`.
pub fn lookup(query: &Message, zone: &Zone) -> Result<Message, Error> {
    RNG.with(|rng| lookup_with(query, zone, &mut rng.borrow_mut()))
}

/// Answers `query` from `zone` (the algorithm of
/// <https://www.usenix.org/sites/default/files/styles/article_embedded/public/tree.png>):
///
/// - no question: `FORMERR`;
/// - a name at or below `NS` records other than the apex's: a referral to
///   them, with the addresses the zone has for them (but the zone answers for
///   the `DS` records there, RFC 4035 section 3.1.4.1);
/// - records named exactly like the question: the records of its type
///   (shuffled, RFC 2181 §5), else its `CNAME`s, else no data with the
///   `SOA`;
/// - otherwise the closest enclosing wildcard's records, renamed to the
///   question's name, chosen the same way;
/// - otherwise the `SOA` (an `SOA` question at the apex is answered with
///   it), with `NXDOMAIN` unless a name below the question's has records.
///
/// Shuffles draw from `rng` as PHP's `shuffle()` draws from its Mersenne
/// Twister, so a seeded generator orders answers as PHP after `mt_srand()`.
///
/// PHP: `Zone\Resolver::lookup()`.
pub fn lookup_with(query: &Message, zone: &Zone, rng: &mut Mt19937) -> Result<Message, Error> {
    let Some(question) = query.questions().first() else {
        return Message::response(query.header(), RCODE_FORMERR).authoritative(true).build();
    };
    let name = question.name();
    if let Some(owner) = zone.delegation(name)
        && (question.ty != Record::TYPE_DS || name != owner)
    {
        return referral(query, zone, owner);
    }
    let records = records(name, zone);
    if records.is_empty() {
        if question.ty == Record::TYPE_SOA && name == zone.name() {
            return soa_apex(query, zone);
        }
        // A name with no records of its own still exists when a name below it does
        return negative(query, zone, if zone.exists(name) { RCODE_NOERROR } else { RCODE_NXDOMAIN });
    }
    if records[0].name() == name { exact(records, query, zone, rng) } else { wildcard(records, query, zone, rng) }
}

/// Refers the query to the nameservers `owner` is delegated to, with the
/// addresses this zone holds for them.
fn referral(query: &Message, zone: &Zone, owner: &[u8]) -> Result<Message, Error> {
    let nameservers: Vec<Record> =
        zone.records().iter().filter(|r| r.name() == owner && r.ty() == Record::TYPE_NS).cloned().collect();
    let targets: Vec<Vec<u8>> = nameservers
        .iter()
        .map(|r| {
            let end = r.rdata().iter().rposition(|&b| b != b'.').map_or(0, |i| i + 1);
            r.rdata()[..end].to_ascii_lowercase()
        })
        .collect();
    let addresses = zone
        .records()
        .iter()
        .filter(|r| matches!(r.ty(), Record::TYPE_A | Record::TYPE_AAAA) && targets.iter().any(|t| t == r.name()))
        .cloned()
        .collect();
    Message::response(query.header(), RCODE_NOERROR)
        .questions(query.questions().to_vec())
        .authority(nameservers)
        .additional(addresses)
        .build()
}

fn negative(query: &Message, zone: &Zone, response_code: u8) -> Result<Message, Error> {
    Message::response(query.header(), response_code)
        .questions(query.questions().to_vec())
        .authority(vec![zone.soa().clone()])
        .authoritative(true)
        .build()
}

fn soa_apex(query: &Message, zone: &Zone) -> Result<Message, Error> {
    Message::response(query.header(), RCODE_NOERROR)
        .questions(query.questions().to_vec())
        .answers(vec![zone.soa().clone()])
        .authoritative(true)
        .build()
}

fn answer(query: &Message, answers: Vec<Record>) -> Result<Message, Error> {
    Message::response(query.header(), RCODE_NOERROR)
        .questions(query.questions().to_vec())
        .answers(answers)
        .authoritative(true)
        .build()
}

/// The records, of every type, that answer `name`: its own, or those of the
/// wildcard that covers it.
///
/// PHP: `Zone\Resolver::records()`.
pub fn records<'z>(name: &[u8], zone: &'z Zone) -> Vec<&'z Record> {
    let exact: Vec<&Record> = zone.records().iter().filter(|r| r.name() == name).collect();
    if !exact.is_empty() {
        return exact;
    }
    match closest_wildcard(name, zone) {
        Some(wildcard) => zone.records().iter().filter(|r| r.name() == wildcard).collect(),
        None => Vec::new(),
    }
}

/// The wildcard that covers a name with no records, at any depth below it
/// (RFC 4592).
///
/// A name that exists between the two hides the wildcard. The name itself
/// does not: when only names below it have records, the wildcard directly
/// above still answers for it. That departs from RFC 4592, but zones rely on
/// it.
fn closest_wildcard<'z>(name: &[u8], zone: &'z Zone) -> Option<&'z [u8]> {
    let mut rest = name;
    while let Some(dot) = rest.iter().position(|&b| b == b'.') {
        rest = &rest[dot + 1..];
        if let Some(record) = zone.records().iter().find(|r| r.name().strip_prefix(b"*.") == Some(rest)) {
            return Some(record.name());
        }
        if zone.exists(rest) {
            return None;
        }
    }
    None
}

fn exact(records: Vec<&Record>, query: &Message, zone: &Zone, rng: &mut Mt19937) -> Result<Message, Error> {
    let question = &query.questions()[0];
    if question.ty == Record::TYPE_SOA && question.name() == zone.name() {
        return soa_apex(query, zone);
    }
    let of_type: Vec<Record> = records.iter().filter(|r| r.ty() == question.ty).map(|r| (*r).clone()).collect();
    if !of_type.is_empty() {
        return answer(query, shuffle(of_type, rng));
    }
    let cnames: Vec<Record> = records.iter().filter(|r| r.ty() == Record::TYPE_CNAME).map(|r| (*r).clone()).collect();
    if !cnames.is_empty() {
        return answer(query, cnames);
    }
    negative(query, zone, RCODE_NOERROR)
}

fn wildcard(records: Vec<&Record>, query: &Message, zone: &Zone, rng: &mut Mt19937) -> Result<Message, Error> {
    let question = &query.questions()[0];
    let of_type: Vec<Record> =
        records.iter().filter(|r| r.ty() == question.ty).map(|r| (*r).clone().with_name(question.name())).collect();
    if !of_type.is_empty() {
        return answer(query, shuffle(of_type, rng));
    }
    let cnames: Vec<Record> = records
        .iter()
        .filter(|r| r.ty() == Record::TYPE_CNAME)
        .map(|r| (*r).clone().with_name(question.name()))
        .collect();
    if !cnames.is_empty() {
        return answer(query, cnames);
    }
    negative(query, zone, RCODE_NOERROR)
}

/// PHP's `shuffle()`: Fisher-Yates from the end, each swap index drawn as
/// `mt_rand(0, n)`.
fn shuffle(mut records: Vec<Record>, rng: &mut Mt19937) -> Vec<Record> {
    if records.len() <= 1 {
        return records;
    }
    let mut left = records.len() - 1;
    while left > 0 {
        let index = rng.range(0, left as i64) as usize;
        if index != left {
            records.swap(left, index);
        }
        left -= 1;
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Question;

    #[test]
    fn names_under_delegated_subzone_return_non_authoritative_referral() {
        let soa = Record::new("example.com", Record::TYPE_SOA)
            .with_ttl(3600)
            .with_rdata("ns1.example.com hostmaster.example.com 1 7200 3600 1209600 300");
        let zone = Zone::new(
            "example.com",
            vec![
                Record::new("example.com", Record::TYPE_NS).with_ttl(3600).with_rdata("ns1.example.com"),
                Record::new("*.example.com", Record::TYPE_A).with_ttl(60).with_rdata("192.0.2.1"),
                Record::new("sub.example.com", Record::TYPE_NS).with_ttl(3600).with_rdata("ns.other.net"),
            ],
            soa,
        )
        .unwrap();

        let query = Message::query(Question::new("www.sub.example.com", Record::TYPE_A), Some(1), true);
        let resp = lookup(&query, &zone).unwrap();
        assert_eq!(resp.header().response_code, RCODE_NOERROR);
        assert!(!resp.header().authoritative);
        assert!(resp.answers().is_empty());
        assert_eq!(resp.authority().len(), 1);
        assert_eq!(resp.authority()[0].name(), b"sub.example.com");
        assert_eq!(resp.authority()[0].ty(), Record::TYPE_NS);
        assert_eq!(resp.authority()[0].rdata(), b"ns.other.net");

        // Apex NS queries remain authoritative.
        let apex_query = Message::query(Question::new("example.com", Record::TYPE_NS), Some(2), true);
        let apex_resp = lookup(&apex_query, &zone).unwrap();
        assert!(apex_resp.header().authoritative);
        assert_eq!(apex_resp.answers().len(), 1);

        // The zone answers for the DS records of what it delegates, and sends the nameservers' addresses it has
        let ds_query = Message::query(Question::new("sub.example.com", Record::TYPE_DS), Some(3), true);
        assert!(lookup(&ds_query, &zone).unwrap().header().authoritative);
        let mut records = zone.records().to_vec();
        records.extend([
            Record::new("deep.sub2.example.com", Record::TYPE_NS).with_rdata("ns.example.com."),
            Record::new("ns.example.com", Record::TYPE_A).with_rdata("192.0.2.53"),
            Record::new("a.name.empty.example.com", Record::TYPE_A).with_rdata("192.0.2.3"),
        ]);
        let zone = Zone::new("example.com", records, zone.soa().clone()).unwrap();
        let ask =
            |name: &str| lookup(&Message::query(Question::new(name, Record::TYPE_A), Some(4), true), &zone).unwrap();
        assert_eq!(ask("www.deep.sub2.example.com").additional()[0].rdata(), b"192.0.2.53");

        // A name with records only below it exists, and hides the wildcard from the names it has not
        assert_eq!(ask("name.empty.example.com").header().response_code, RCODE_NOERROR);
        assert!(ask("name.empty.example.com").answers().is_empty());
        assert_eq!(ask("missing.empty.example.com").header().response_code, RCODE_NXDOMAIN);
        // but the wildcard directly above still answers for it, and covers names at any depth
        assert_eq!(ask("empty.example.com").answers()[0].rdata(), b"192.0.2.1");
        assert_eq!(ask("x.y.example.com").answers()[0].rdata(), b"192.0.2.1");
    }
}
