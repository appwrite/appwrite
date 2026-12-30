//! `zone::Reader` against nameservers on this machine: `ReaderTest` and
//! `BatchTest` of the PHP package.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
use utopia_async::net::TcpListener;
use utopia_dns::message::{Message, RCODE_REFUSED, Record};
use utopia_dns::zone::{self, Reader, Zone};

/// A nameserver on a port of its own.
struct Nameserver {
    address: String,
    /// The names it was asked for.
    asked: Arc<Mutex<Vec<String>>>,
}

impl Nameserver {
    /// Serves `records`, closing the connection on the names in `fail` and
    /// refusing the name `refuse`.
    async fn start(records: &[Record], fail: &'static [&'static str], refuse: &'static str) -> Nameserver {
        let soa = Record::new("example.com", Record::TYPE_SOA)
            .with_ttl(3600)
            .with_rdata("ns1.example.net hostmaster.example.net 1 7200 3600 1209600 300");
        let zone = Zone::new("example.com", records.to_vec(), soa).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        utopia_async::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut length = [0; 2];
                stream.read_exact(&mut length).await.unwrap();
                let mut packet = vec![0; usize::from(u16::from_be_bytes(length))];
                stream.read_exact(&mut packet).await.unwrap();
                let query = Message::decode(&packet).unwrap();
                let name = String::from_utf8_lossy(query.questions()[0].name()).into_owned();
                log.lock().unwrap().push(name.clone());
                if fail.contains(&name.as_str()) {
                    continue;
                }
                let answer = if name == refuse {
                    Message::response(query.header(), RCODE_REFUSED)
                        .questions(query.questions().to_vec())
                        .build()
                        .unwrap()
                } else {
                    zone::lookup(&query, &zone).unwrap()
                };
                let answer = answer.encode(None).unwrap();
                stream.write_all(&(answer.len() as u16).to_be_bytes()).await.unwrap();
                stream.write_all(&answer).await.unwrap();
            }
        });
        Nameserver { address, asked }
    }

    fn asked(&self, name: &str) -> bool {
        self.asked.lock().unwrap().iter().any(|asked| asked == name)
    }
}

fn record(name: &str, ty: u16, rdata: &str) -> Record {
    Record::new(name, ty).with_ttl(300).with_rdata(rdata)
}

async fn read(servers: &[&Nameserver]) -> Vec<String> {
    let servers: Vec<&str> = servers.iter().map(|server| server.address.as_str()).collect();
    let records = Reader::new(&servers).unwrap().read("Example.com.").await.unwrap();
    let mut records: Vec<String> = records
        .iter()
        .map(|record| {
            let ty = Record::type_code_to_name(record.ty()).unwrap();
            format!("{} {ty} {}", String::from_utf8_lossy(record.name()), String::from_utf8_lossy(record.rdata()))
        })
        .collect();
    records.sort();
    records
}

#[utopia_async::test]
async fn reads_common_names_and_the_names_they_point_at() {
    let server = Nameserver::start(
        &[
            record("example.com", Record::TYPE_A, "203.0.113.10"),
            record("example.com", Record::TYPE_MX, "inbound.example.com").with_priority(10),
            record("inbound.example.com", Record::TYPE_A, "203.0.113.20"),
            record("www.example.com", Record::TYPE_CNAME, "example.com"),
            record("_dmarc.example.com", Record::TYPE_TXT, "v=DMARC1; p=none"),
            record("unlisted.example.com", Record::TYPE_A, "203.0.113.30"),
        ],
        &[],
        "",
    )
    .await;

    assert_eq!(
        read(&[&server]).await,
        [
            "_dmarc.example.com TXT v=DMARC1; p=none",
            "example.com A 203.0.113.10",
            "example.com MX inbound.example.com",
            "inbound.example.com A 203.0.113.20",
            "www.example.com CNAME example.com",
        ]
    );
}

#[utopia_async::test]
async fn returns_a_wildcard_once_and_a_delegated_name_as_its_ns_records() {
    let server = Nameserver::start(
        &[
            record("*.example.com", Record::TYPE_A, "203.0.113.10"),
            record("*.example.com", Record::TYPE_CAA, "0 issue \"letsencrypt.org\""),
            record("api.example.com", Record::TYPE_A, "203.0.113.40"),
            record("shop.example.com", Record::TYPE_NS, "ns1.example.net"),
        ],
        &[],
        "",
    )
    .await;

    assert_eq!(
        read(&[&server]).await,
        [
            "*.example.com A 203.0.113.10",
            "*.example.com CAA 0 issue \"letsencrypt.org\"",
            "api.example.com A 203.0.113.40",
            "shop.example.com NS ns1.example.net",
        ]
    );
}

#[utopia_async::test]
async fn asks_the_other_servers_only_what_the_first_fails_to_answer() {
    let records = [record("www.example.com", Record::TYPE_A, "203.0.113.10")];
    // Both fail one name, as either can be the first to answer.
    let one = Nameserver::start(&records, &["www.example.com"], "").await;
    let two = Nameserver::start(&records, &["api.example.com"], "").await;

    assert_eq!(read(&[&one, &two]).await, ["www.example.com A 203.0.113.10"]);
    assert!(one.asked("blog.example.com") != two.asked("blog.example.com"));
}

#[utopia_async::test]
async fn skips_a_name_every_server_refuses() {
    let records = [record("git.example.com", Record::TYPE_CNAME, "git.corp.example.com")];
    let server = Nameserver::start(&records, &[], "git.corp.example.com").await;

    assert_eq!(read(&[&server]).await, ["git.example.com CNAME git.corp.example.com"]);
    assert!(server.asked("git.corp.example.com"));
}

#[utopia_async::test]
async fn fails_rather_than_returning_part_of_a_zone() {
    let down = Nameserver::start(&[], &["example.com"], "").await;
    let err = Reader::new(&[&down.address]).unwrap().read("example.com").await.unwrap_err();
    assert_eq!(err.to_string(), "No nameserver answered for 'example.com'.");

    let partial = Nameserver::start(&[], &["www.example.com"], "").await;
    let err = Reader::new(&[&partial.address]).unwrap().read("example.com").await.unwrap_err();
    assert_eq!(err.to_string(), "No nameserver of the zone answered for 'www.example.com'.");
}

#[utopia_async::test]
async fn a_silent_server_costs_one_timeout() {
    // Connections are accepted by the system, and nothing ever answers.
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let silent = silent.local_addr().unwrap().to_string();
    let up = Nameserver::start(&[record("example.com", Record::TYPE_A, "203.0.113.10")], &[], "").await;

    let start = Instant::now();
    let records = Reader::new(&[&silent, &up.address]).unwrap().read("example.com").await.unwrap();
    assert_eq!(records.len(), 1);
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[utopia_async::test]
async fn a_read_can_run_in_a_task_of_its_own() {
    let server = Nameserver::start(&[record("example.com", Record::TYPE_A, "203.0.113.10")], &[], "").await;
    let reader = Reader::new(&[&server.address]).unwrap().with_concurrency(1);

    let records = utopia_async::spawn(async move { reader.read("example.com").await }).await.unwrap().unwrap();
    assert_eq!(records[0].rdata(), b"203.0.113.10");
}

#[test]
fn servers_must_be_ip_addresses() {
    assert!(Reader::new(&["ns1.example.com"]).is_err());
}
