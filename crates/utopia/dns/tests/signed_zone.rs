//! A signed zone asked through the server: every signature is checked without the signer's code, and
//! every proof lists exactly the types that exist.

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_ASN1_SIGNING, ECDSA_P256_SHA256_FIXED, EcdsaKeyPair, KeyPair, UnparsedPublicKey,
};
use utopia_dns::dnssec::{Key, Keyset, PublicKey, Signer};
use utopia_dns::message::{Edns, Message, Question, RCODE_NOERROR, Record, domain};
use utopia_dns::resolver::Resolver;
use utopia_dns::{Error, Handler, Protocol, Query, Server, Zone};

struct Signed {
    zone: Zone,
    signer: Signer,
}

impl Resolver for Signed {
    async fn resolve(&self, query: &Query) -> Result<Message, Error> {
        self.signer.lookup(&query.message, &self.zone)
    }
}

async fn ask(server: &Server<Signed>, name: &str, ty: u16, edns: Option<Edns>) -> Message {
    let query = Message::query(Question::new(name, ty), None, true);
    let query = if let Some(edns) = edns { query.with_edns(edns) } else { query };
    let packet = server.handle(&query.encode(None).unwrap(), "127.0.0.1", 5300, Protocol::Udp).await;
    Message::decode(&packet).unwrap()
}

fn types(records: &[Record]) -> Vec<u16> {
    records.iter().map(Record::ty).collect()
}

fn bytes(record: &Record) -> Vec<u8> {
    php_std::encoding::hex2bin(record.rdata()).unwrap()
}

/// Checks the last record is a valid signature of the ones before it.
fn assert_signed(records: &[Record], key: &[u8]) {
    let (signature, records) = records.split_last().unwrap();
    assert_eq!(signature.ty(), Record::TYPE_RRSIG);
    let rdata = bytes(signature);
    let (fields, value) = rdata.split_at(rdata.len() - 64);

    let mut set: Vec<Vec<u8>> = records
        .iter()
        .map(|record| {
            let rdata = record.encode_rdata().unwrap();
            if record.ty() == Record::TYPE_CNAME { rdata.to_ascii_lowercase() } else { rdata }
        })
        .collect();
    set.sort();
    let mut data = fields.to_vec();
    for item in set {
        data.extend(domain::encode(signature.name()).unwrap());
        data.extend(records[0].ty().to_be_bytes());
        data.extend(Record::CLASS_IN.to_be_bytes());
        data.extend((signature.ttl() as u32).to_be_bytes());
        data.extend((item.len() as u16).to_be_bytes());
        data.extend(item);
    }
    let public = [&[4], &key[4..]].concat();
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public).verify(&data, value).unwrap();
}

/// The types an `NSEC` record lists.
fn proven(proof: &Record) -> Vec<u16> {
    let rdata = bytes(proof);
    let mut offset = 0;
    while rdata[offset] != 0 {
        offset += usize::from(rdata[offset]) + 1;
    }
    offset += 1;
    let mut types = Vec::new();
    while offset < rdata.len() {
        let length = usize::from(rdata[offset + 1]);
        for bit in 0..length * 8 {
            if rdata[offset + 2 + bit / 8] & (0x80 >> (bit % 8)) != 0 {
                types.push(u16::from(rdata[offset]) * 256 + bit as u16);
            }
        }
        offset += 2 + length;
    }
    types
}

#[utopia_async::test]
async fn answers_are_signed_and_proofs_list_what_exists() {
    let record = |name: &str, ty: u16, rdata: &str| Record::new(name, ty).with_ttl(60).with_rdata(rdata);
    let zone = Zone::new(
        "signed.test",
        vec![
            record("signed.test", Record::TYPE_A, "203.0.113.1"),
            record("signed.test", Record::TYPE_A, "203.0.113.2"),
            record("*.signed.test", Record::TYPE_CNAME, "Signed.test"),
            record("mail.signed.test", Record::TYPE_MX, "mx.signed.test").with_priority(10),
            record("child.signed.test", Record::TYPE_NS, "ns1.test.io"),
            record("a.name.empty.signed.test", Record::TYPE_A, "203.0.113.3"),
        ],
        record("signed.test", Record::TYPE_SOA, "ns1.appwrite.zone team.appwrite.io 1 7200 1800 1209600 30"),
    )
    .unwrap();
    let server = Server::new(Signed { zone, signer: Signer::new(Key::new(&Key::generate().unwrap()).unwrap()) });
    let dnssec = Some(Edns { dnssec: true, ..Edns::default() });

    let keys = ask(&server, "signed.test", Record::TYPE_DNSKEY, dnssec).await;
    assert_eq!(types(keys.answers()), [Record::TYPE_DNSKEY, Record::TYPE_RRSIG]);
    let key = bytes(&keys.answers()[0]);
    assert_signed(keys.answers(), &key);

    // EDNS is answered with EDNS, and signatures are sent only to clients that ask for them
    assert!(Edns::from_message(&keys).unwrap().dnssec);
    let plain = ask(&server, "signed.test", Record::TYPE_A, Some(Edns::default())).await;
    assert_eq!(types(plain.answers()), [Record::TYPE_A, Record::TYPE_A]);
    assert!(!Edns::from_message(&plain).unwrap().dnssec);
    assert_eq!(Edns::from_message(&ask(&server, "signed.test", Record::TYPE_A, None).await), None);

    for (name, ty, expected) in [
        ("signed.test", Record::TYPE_A, vec![Record::TYPE_A, Record::TYPE_A, Record::TYPE_RRSIG]),
        ("www.signed.test", Record::TYPE_A, vec![Record::TYPE_CNAME, Record::TYPE_RRSIG]),
        // Only a name below this one has records: the wildcard above answers it
        ("empty.signed.test", Record::TYPE_A, vec![Record::TYPE_CNAME, Record::TYPE_RRSIG]),
        ("mail.signed.test", Record::TYPE_MX, vec![Record::TYPE_MX, Record::TYPE_RRSIG]),
    ] {
        let response = ask(&server, name, ty, dnssec).await;
        assert_eq!(types(response.answers()), expected, "{name}");
        assert_signed(response.answers(), &key);
    }

    // What is missing is proven by listing what exists. A type left out here takes the name down:
    // resolvers reuse the proof to answer that type with nothing.
    let (rrsig, nsec) = (Record::TYPE_RRSIG, Record::TYPE_NSEC);
    for (name, ty, expected) in [
        ("signed.test", Record::TYPE_TXT, vec![Record::TYPE_A, Record::TYPE_SOA, rrsig, nsec, Record::TYPE_DNSKEY]),
        ("mail.signed.test", Record::TYPE_A, vec![Record::TYPE_MX, rrsig, nsec]),
        ("name.empty.signed.test", Record::TYPE_A, vec![rrsig, nsec]),
        ("missing.empty.signed.test", Record::TYPE_A, vec![rrsig, nsec, Record::TYPE_NXNAME]),
        ("child.signed.test", Record::TYPE_DS, vec![Record::TYPE_NS, rrsig, nsec]),
        ("www.child.signed.test", Record::TYPE_A, vec![Record::TYPE_NS, rrsig, nsec]),
    ] {
        let response = ask(&server, name, ty, dnssec).await;
        assert_eq!(response.header().response_code, RCODE_NOERROR, "{name}");
        assert!(response.answers().is_empty(), "{name}");
        let (first, signed) = response.authority().split_at(response.authority().len() - 2);
        if name == "www.child.signed.test" {
            // A referral isn't signed: the child zone vouches for its own nameservers
            assert_eq!(types(first), [Record::TYPE_NS], "{name}");
        } else {
            assert_eq!(types(first), [Record::TYPE_SOA, rrsig], "{name}");
            assert_signed(first, &key);
        }
        assert_eq!(types(signed), [nsec, rrsig], "{name}");
        assert_eq!(proven(&signed[0]), expected, "{name}");
        assert_eq!(signed[0].ttl(), 30, "{name}");
        assert_signed(signed, &key);
    }
}

#[utopia_async::test]
async fn a_main_key_kept_elsewhere_signs_only_the_keys() {
    let pair = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_ASN1_SIGNING).unwrap();
    let main = PublicKey::new(&pair.public_key().as_ref()[1..]).unwrap();
    let working = Key::new(&Key::generate().unwrap()).unwrap().with_flags(Key::WORKING);
    let kms = async |data: &[u8]| Ok(pair.sign(&SystemRandom::new(), data).unwrap().as_ref().to_vec());
    let published = [working.public_key().clone()];
    let keyset = Keyset::sign("keyset.test", &main, &published, Keyset::TTL, Keyset::VALIDITY, kms).await.unwrap();
    // A signature by any other key would take the zone down
    let wrong = working.public_key();
    assert!(Keyset::sign("keyset.test", wrong, &[], Keyset::TTL, Keyset::VALIDITY, kms).await.is_err());

    let stored = Keyset::parse(&keyset.to_string()).unwrap();
    assert_eq!(stored, keyset);
    // Whoever stores a keyset can check it: one that was changed or belongs to another zone takes the domain offline
    assert!(stored.verify());
    assert_eq!(stored.main().unwrap(), main);
    let text = keyset.to_string();
    let last = if text.ends_with('0') { "1" } else { "0" };
    for changed in [
        text.replacen("keyset.test", "other.test", 1),
        text.replacen("3600", "60", 1),
        text.lines().enumerate().filter(|(line, _)| *line != 2).map(|(_, line)| line).collect::<Vec<_>>().join("\n"),
        format!("{}{last}", &text[..text.len() - 1]),
        text.lines().enumerate().map(|(i, line)| if i == 1 { &line[2..] } else { line }).collect::<Vec<_>>().join("\n"),
    ] {
        assert!(!Keyset::parse(&changed).unwrap().verify(), "{changed}");
    }
    let zone = Zone::new(
        "keyset.test",
        vec![Record::new("keyset.test", Record::TYPE_A).with_ttl(60).with_rdata("203.0.113.4")],
        Record::new("keyset.test", Record::TYPE_SOA)
            .with_ttl(60)
            .with_rdata("ns1.appwrite.zone team.appwrite.io 1 7200 1800 1209600 30"),
    )
    .unwrap();
    let key = working.public().to_vec();
    let signer = Signer::new(working).with_keyset(stored).unwrap();
    let other = Zone::new("other.test", vec![], zone.soa().clone().with_name("other.test")).unwrap();
    let query = Message::query(Question::new("other.test", Record::TYPE_A), None, true);
    assert!(signer.lookup(&query, &other).is_err());

    let server = Server::new(Signed { zone, signer });
    let dnssec = Some(Edns { dnssec: true, ..Edns::default() });

    let keys = ask(&server, "keyset.test", Record::TYPE_DNSKEY, dnssec).await;
    assert_eq!(types(keys.answers()), [Record::TYPE_DNSKEY, Record::TYPE_DNSKEY, Record::TYPE_RRSIG]);
    assert_eq!([bytes(&keys.answers()[0]), bytes(&keys.answers()[1])], [main.public().to_vec(), key.clone()]);
    assert_signed(keys.answers(), main.public());
    assert_signed(ask(&server, "keyset.test", Record::TYPE_A, dnssec).await.answers(), &key);
    let missing = ask(&server, "missing.keyset.test", Record::TYPE_A, dnssec).await;
    assert_signed(&missing.authority()[missing.authority().len() - 2..], &key);
}
