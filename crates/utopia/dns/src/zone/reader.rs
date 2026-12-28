//! Reading a zone from the nameservers serving it.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::{StreamExt, stream};

use crate::Error;
use crate::client::Client;
use crate::lookup::parse;
use crate::message::{Message, Question, RCODE_NOERROR, RCODE_NXDOMAIN, RCODE_REFUSED, Record};

/// Names zones usually hold. The apex is the empty one.
const NAMES: &[&str] = &[
    "",
    "www",
    "api",
    "app",
    "admin",
    "assets",
    "auth",
    "beta",
    "blog",
    "cdn",
    "chat",
    "cloud",
    "cpanel",
    "dashboard",
    "demo",
    "dev",
    "docs",
    "email",
    "files",
    "forum",
    "ftp",
    "git",
    "go",
    "help",
    "images",
    "img",
    "imap",
    "intranet",
    "links",
    "m",
    "mail",
    "media",
    "mx",
    "news",
    "ns1",
    "ns2",
    "pop",
    "portal",
    "preview",
    "remote",
    "send",
    "shop",
    "smtp",
    "staging",
    "static",
    "status",
    "store",
    "support",
    "test",
    "vpn",
    "webmail",
    "wiki",
    "autoconfig",
    "autodiscover",
    "enterpriseenrollment",
    "enterpriseregistration",
    "lyncdiscover",
    "sip",
];

/// Names zones usually hold `TXT` records under.
const TEXTS: &[&str] = &[
    "_dmarc",
    "_mta-sts",
    "_smtp._tls",
    "_acme-challenge",
    "_github-pages-challenge",
    "_atproto",
    "default._bimi",
    "default._domainkey",
    "dkim._domainkey",
    "google._domainkey",
    "k1._domainkey",
    "k2._domainkey",
    "k3._domainkey",
    "mail._domainkey",
    "mxvault._domainkey",
    "pm._domainkey",
    "protonmail._domainkey",
    "protonmail2._domainkey",
    "protonmail3._domainkey",
    "resend._domainkey",
    "s1._domainkey",
    "s2._domainkey",
    "selector1._domainkey",
    "selector2._domainkey",
    "sig1._domainkey",
    "smtp._domainkey",
    "zoho._domainkey",
    "zmail._domainkey",
    "fm1._domainkey",
    "fm2._domainkey",
    "fm3._domainkey",
];

/// Names zones usually hold `SRV` records under.
const SERVICES: &[&str] = &[
    "_autodiscover._tcp",
    "_caldavs._tcp",
    "_carddavs._tcp",
    "_imaps._tcp",
    "_minecraft._tcp",
    "_sip._tls",
    "_sip._tcp",
    "_sip._udp",
    "_sipfederationtls._tcp",
    "_submission._tcp",
    "_submissions._tcp",
    "_xmpp-client._tcp",
    "_xmpp-server._tcp",
];

/// Asked for besides `A`.
const TYPES: &[u16] = &[Record::TYPE_AAAA, Record::TYPE_MX, Record::TYPE_TXT, Record::TYPE_NS, Record::TYPE_CAA];

/// Asked of a random name, to find a wildcard.
const WILDCARD_TYPES: &[u16] =
    &[Record::TYPE_AAAA, Record::TYPE_MX, Record::TYPE_TXT, Record::TYPE_NS, Record::TYPE_CAA, Record::TYPE_SRV];

/// Names followed from targets, so a zone that keeps pointing deeper cannot
/// keep the read running.
const MAX_FOLLOWED: usize = 50;

/// How long a server has to show it is up. Enough for one lost packet to be
/// sent again.
const PROBE_TIMEOUT: Duration = Duration::from_millis(2500);

/// How long a server has for each question after that.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Reads a zone from the nameservers serving it, for a zone nobody can
/// transfer or export.
///
/// DNS cannot list a zone, so this asks for the names zones usually hold,
/// and for the names their records point at. A name outside those is not
/// found: only a zone file has every record.
///
/// Each question has a TCP connection of its own: some servers, Cloudflare's
/// among them, close a connection after one answer.
///
/// PHP: `Utopia\DNS\Zone\Reader`.
#[derive(Debug, Clone)]
pub struct Reader {
    servers: Vec<(String, u16)>,
    concurrency: usize,
}

/// A name to ask for, relative to the zone, and the types besides `A`.
struct Name {
    name: Vec<u8>,
    types: &'static [u16],
}

/// What a server said about a question.
enum Answer {
    /// Nothing usable yet.
    Unknown,
    /// Every server asked so far refuses it.
    Refused,
    /// The name holds nothing here.
    Empty,
    /// An answer to read records from.
    Message(Message),
}

impl Reader {
    /// A reader of the zone served by `servers`, given as `ip`, `ip:port`,
    /// `[ipv6]` or `[ipv6]:port` (port 53 by default).
    ///
    /// Nameservers are chosen by whoever holds the zone, so check that the
    /// addresses are public first.
    ///
    /// Fails with [`Error::InvalidArgument`] when one is not an IP address
    /// with an optional valid port.
    ///
    /// PHP: `new Reader($servers)`, whose servers have no port.
    pub fn new<S: AsRef<str>>(servers: &[S]) -> Result<Reader, Error> {
        let servers = servers.iter().map(|s| parse(s.as_ref())).collect::<Result<_, _>>()?;
        Ok(Reader { servers, concurrency: 10 })
    }

    /// Asks `concurrency` questions at a time (10 by default, at least 1).
    ///
    /// PHP: `new Reader($servers, new Batch($concurrency))`.
    pub fn with_concurrency(mut self, concurrency: usize) -> Self {
        self.concurrency = concurrency.max(1);
        self
    }

    /// The records found, named in full. A wildcard is returned once, as
    /// `*.example.com`, and a name delegated to other nameservers as its
    /// `NS` records.
    ///
    /// Fails with [`Error::Exception`] when no nameserver answers, rather
    /// than returning part of the zone.
    ///
    /// PHP: `read()`.
    pub async fn read(&self, zone: &str) -> Result<Vec<Record>, Error> {
        let zone = zone.trim_end_matches('.').to_ascii_lowercase().into_bytes();
        let servers = self.up(&zone).await?;
        let suffix = [b".", zone.as_slice()].concat();

        // A name nobody would create only answers when the zone has a wildcard.
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|e| Error::exception(e.to_string()))?;
        let probe = format!("utopia-{:016x}", u64::from_be_bytes(random)).into_bytes();

        let mut names = vec![Name { name: probe.clone(), types: WILDCARD_TYPES }];
        for (list, types) in [(NAMES, TYPES), (TEXTS, &[Record::TYPE_TXT]), (SERVICES, &[Record::TYPE_SRV])] {
            names.extend(list.iter().map(|name| Name { name: name.as_bytes().to_vec(), types }));
        }
        let mut seen: HashSet<Vec<u8>> = names.iter().map(|name| name.name.clone()).collect();
        let mut wildcard: Vec<Record> = Vec::new();
        let mut found: Vec<Record> = Vec::new();
        let mut followed = 0;

        while !names.is_empty() {
            let mut next = Vec::new();
            for (name, records) in names.iter().zip(self.lookup(&servers, &zone, &names).await?) {
                if name.name == probe {
                    if !records.is_empty() {
                        seen.insert(b"*".to_vec());
                    }
                    let owner = [b"*", suffix.as_slice()].concat();
                    found.extend(records.iter().map(|record| record.clone().with_name(&owner)));
                    wildcard = records;
                    continue;
                }
                // The wildcard already answers for a name that holds nothing of its own.
                let covers = |ty: u16| ty == Record::TYPE_A || ty == Record::TYPE_CNAME || name.types.contains(&ty);
                if values(&records, |_| true) == values(&wildcard, covers) {
                    continue;
                }

                for record in &records {
                    let points = [Record::TYPE_CNAME, Record::TYPE_MX, Record::TYPE_NS, Record::TYPE_SRV];
                    let target = record.rdata().to_ascii_lowercase();
                    let Some(target) = target.strip_suffix(suffix.as_slice()) else { continue };
                    if points.contains(&record.ty()) && followed < MAX_FOLLOWED && seen.insert(target.to_vec()) {
                        followed += 1;
                        next.push(Name { name: target.to_vec(), types: TYPES });
                    }
                }
                found.extend(records);
            }
            names = next;
        }
        Ok(found)
    }

    /// What each name holds: its `CNAME` alone, the `NS` records delegating
    /// it elsewhere, or its `A` records and every record of its types. `A`
    /// is asked first, as it tells which names need no more.
    async fn lookup(&self, servers: &[Client], zone: &[u8], names: &[Name]) -> Result<Vec<Vec<Record>>, Error> {
        let question = |name: &Name, ty: u16| match name.name.as_slice() {
            b"" => Question::new(zone, ty),
            label => Question::new([label, b".", zone].concat(), ty),
        };
        let mut found = Vec::with_capacity(names.len());
        let mut owners = Vec::new();
        let mut rest = Vec::new();

        let first: Vec<Question> = names.iter().map(|name| question(name, Record::TYPE_A)).collect();
        for (index, (answer, asked)) in self.ask(servers, &first).await?.iter().zip(&first).enumerate() {
            let (records, complete) = records(answer, asked, names[index].name.is_empty());
            found.push(records);
            if !complete {
                owners.extend(names[index].types.iter().map(|_| index));
                rest.extend(names[index].types.iter().map(|&ty| question(&names[index], ty)));
            }
        }

        for ((answer, asked), &index) in self.ask(servers, &rest).await?.iter().zip(&rest).zip(&owners) {
            let (records, complete) = records(answer, asked, names[index].name.is_empty());
            if complete {
                found[index] = records;
            } else {
                found[index].extend(records);
            }
        }
        Ok(found)
    }

    /// The answer to each question. The first server is asked everything,
    /// and the others only what it could not answer.
    ///
    /// Fails with [`Error::Exception`] when no server can tell.
    async fn ask(&self, servers: &[Client], questions: &[Question]) -> Result<Vec<Answer>, Error> {
        let mut answers: Vec<Answer> = questions.iter().map(|_| Answer::Unknown).collect();

        // Twice, as a busy server can drop a connection it would accept a
        // moment later. A refusal is final by then.
        for (round, server) in servers.iter().map(|s| (0, s)).chain(servers.iter().map(|s| (1, s))) {
            let left: Vec<usize> = (0..questions.len())
                .filter(|&index| match answers[index] {
                    Answer::Unknown => true,
                    Answer::Refused => round == 0,
                    Answer::Empty | Answer::Message(_) => false,
                })
                .collect();
            if left.is_empty() {
                break;
            }

            // Once a server times out, its questions not sent yet fail too
            // rather than wait as well.
            let silent = &AtomicBool::new(false);
            let results: Vec<(usize, Option<Answer>)> = stream::iter(left)
                .map(|index| async move {
                    if silent.load(Ordering::Relaxed) {
                        return (index, None);
                    }
                    match exchange(server, &questions[index], TIMEOUT).await {
                        None => {
                            silent.store(true, Ordering::Relaxed);
                            (index, None)
                        }
                        Some(result) => (index, answer(result)),
                    }
                })
                .buffer_unordered(self.concurrency)
                .collect()
                .await;
            for (index, answer) in results {
                if let Some(answer) = answer {
                    answers[index] = answer;
                }
            }
        }

        match answers.iter().position(|answer| matches!(answer, Answer::Unknown)) {
            None => Ok(answers),
            Some(index) => {
                let name = String::from_utf8_lossy(questions[index].name());
                Err(Error::exception(format!("No nameserver of the zone answered for '{name}'.")))
            }
        }
    }

    /// The servers that answer for the zone, fastest first, as they can be a
    /// continent apart.
    ///
    /// Fails with [`Error::Exception`] when there is none.
    async fn up(&self, zone: &[u8]) -> Result<Vec<Client>, Error> {
        let clients = self
            .servers
            .iter()
            .map(|(host, port)| Client::new(host, *port, TIMEOUT, true))
            .collect::<Result<Vec<_>, _>>()?;
        let question = &Question::new(zone, Record::TYPE_SOA);
        let up: Vec<Client> = stream::iter(clients)
            .map(|client| async move {
                let answer = exchange(&client, question, PROBE_TIMEOUT).await;
                matches!(answer, Some(Ok(message)) if message.header().response_code == RCODE_NOERROR).then_some(client)
            })
            .buffer_unordered(self.concurrency)
            .filter_map(|client| async move { client })
            .collect()
            .await;
        if up.is_empty() {
            let zone = String::from_utf8_lossy(zone);
            return Err(Error::exception(format!("No nameserver answered for '{zone}'.")));
        }
        Ok(up)
    }
}

/// The server's answer, or `None` when it takes longer than `timeout` from
/// connecting to the full answer.
async fn exchange(server: &Client, question: &Question, timeout: Duration) -> Option<Result<Message, Error>> {
    let query = Message::query(question.clone(), None, false);
    utopia_async::timeout(timeout, server.query(&query)).await.ok()
}

/// What a server's reply says about the question, or `None` when it says
/// nothing and another server may know.
fn answer(result: Result<Message, Error>) -> Option<Answer> {
    match result {
        Ok(message) => match message.header().response_code {
            RCODE_NOERROR | RCODE_NXDOMAIN => Some(Answer::Message(message)),
            // Every server here answers for the zone, so a name they refuse
            // is in a zone of its own.
            RCODE_REFUSED => Some(Answer::Refused),
            _ => None,
        },
        // Message refuses an empty answer without the SOA it should carry;
        // some servers leave it out.
        Err(Error::InvalidArgument(_)) => Some(Answer::Empty),
        Err(_) => None,
    }
}

/// The records an answer holds for its question, and whether they are all
/// the name has.
fn records(answer: &Answer, question: &Question, apex: bool) -> (Vec<Record>, bool) {
    let Answer::Message(message) = answer else {
        return (Vec::new(), false);
    };
    let own = |records: &[Record], ty: u16| -> Vec<Record> {
        let named = |record: &Record| {
            let name = record.name();
            name.strip_suffix(b".").unwrap_or(name).eq_ignore_ascii_case(question.name())
        };
        records.iter().filter(|record| record.ty() == ty && named(record)).cloned().collect()
    };

    let cname = own(message.answers(), Record::TYPE_CNAME);
    if !cname.is_empty() {
        return (cname, true);
    }
    if !apex && !message.header().authoritative && message.answers().is_empty() {
        let delegation = own(message.authority(), Record::TYPE_NS);
        if !delegation.is_empty() {
            return (delegation, true);
        }
    }
    (own(message.answers(), question.ty), message.header().response_code == RCODE_NXDOMAIN)
}

/// The data of the records of the types `covers` accepts, in an order that
/// two lists can be compared in.
fn values(records: &[Record], covers: impl Fn(u16) -> bool) -> Vec<(u16, Option<i64>, &[u8])> {
    let mut values: Vec<_> = records
        .iter()
        .filter(|record| covers(record.ty()))
        .map(|record| (record.ty(), record.priority(), record.rdata()))
        .collect();
    values.sort_unstable();
    values
}
