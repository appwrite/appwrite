//! The mail servers no console account may use (`_APP_CONSOLE_MX_DENYLIST`), a port of
//! `Appwrite\Auth\Validator\EmailExchange`.
//!
//! Temporary email services add domains daily, faster than any list of domains, but receive
//! the mail of all of them on a few servers. PHP and Rust share the cached answers.

use std::time::Duration;

use futures_util::stream::{FuturesUnordered, StreamExt};
use php_std::Value;
use serde_json::json;
use utopia_cache::Cache;
use utopia_dns::Client;
use utopia_dns::message::{Message, Question, RCODE_NOERROR, RCODE_NXDOMAIN, Record};

/// `EmailExchange::CACHE_TTL`, in seconds.
const CACHE_TTL: i64 = 3600;
/// `EmailExchange::TIMEOUT`: the longest a lookup can hold up a sign-up.
const TIMEOUT: Duration = Duration::from_millis(300);
const PORT: u16 = 53;

#[derive(Debug, Clone)]
pub struct Exchange {
    /// Hostnames of mail servers, each denied with its subdomains.
    denylist: Vec<String>,
    /// Addresses of the DNS resolvers to ask.
    servers: Vec<String>,
    port: u16,
}

fn normalize(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

impl Exchange {
    pub fn new(denylist: &[String], servers: &[String]) -> Self {
        let denylist = denylist.iter().map(|host| normalize(host)).filter(|host| !host.is_empty()).collect();
        Self { denylist, servers: servers.to_vec(), port: PORT }
    }

    /// Whether a mail server of the domain of `email` is on the deny list. An address whose
    /// mail servers can't be looked up in time is not, so that a DNS outage doesn't stop sign-ups.
    pub async fn denies(&self, cache: &Cache, email: &str) -> bool {
        let domain = normalize(email.rsplit_once('@').map_or("", |(_, domain)| domain));
        if self.denylist.is_empty() || domain.is_empty() {
            return false;
        }
        self.hosts(cache, &domain).await.iter().any(|host| {
            self.denylist.iter().any(|denied| {
                host.strip_suffix(denied.as_str()).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
            })
        })
    }

    /// The mail servers of a domain, none when no resolver answers.
    async fn hosts(&self, cache: &Cache, domain: &str) -> Vec<String> {
        let key = format!("email-exchange:{domain}");
        if let Ok(Some(cached)) = cache.load(&key, CACHE_TTL, "").await
            && let Some(hosts) = cached.to_json().get("hosts").and_then(|hosts| hosts.as_array())
        {
            return hosts.iter().filter_map(|host| host.as_str().map(str::to_owned)).collect();
        }

        let mut answers: FuturesUnordered<_> = self.servers.iter().map(|server| self.query(server, domain)).collect();
        let answered = async {
            while let Some(answer) = answers.next().await {
                if answer.is_some() {
                    return answer;
                }
            }
            None
        };
        let Ok(Some(hosts)) = utopia_async::timeout(TIMEOUT, answered).await else {
            tracing::warn!(domain, "no resolver answered for the mail servers of a domain");
            return Vec::new();
        };
        // Keyed by what a caller types, so the key itself has to expire too.
        let _ = cache.save(&key, &Value::from_json(&json!({ "hosts": hosts })), "", CACHE_TTL).await;
        hosts
    }

    /// What one resolver finds, `None` when it fails.
    ///
    /// Over TCP: an answer cut to fit a datagram could leave out the denied server.
    async fn query(&self, server: &str, domain: &str) -> Option<Vec<String>> {
        let query = Message::query(Question::new(domain, Record::TYPE_MX), None, true);
        let answer = Client::new(server, self.port, TIMEOUT, true).ok()?.query(&query).await.ok()?;
        // Only these two mean the name was looked up; anything else says nothing about its records.
        let code = answer.header().response_code;
        if code != RCODE_NOERROR && code != RCODE_NXDOMAIN {
            return None;
        }
        let records = answer.answers().iter().filter(|record| record.ty() == Record::TYPE_MX);
        Some(records.map(|record| normalize(&String::from_utf8_lossy(record.rdata()))).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
    use utopia_async::net::TcpListener;
    use utopia_cache::Memory;

    use super::*;

    /// A resolver on a port of its own that answers every question with `hosts`, or never when
    /// `None`, and counts the questions.
    async fn resolver(code: u8, hosts: Option<Vec<&'static str>>) -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = asked.clone();
        utopia_async::spawn(async move {
            let mut open = Vec::new();
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                counted.fetch_add(1, Ordering::SeqCst);
                let Some(hosts) = &hosts else {
                    open.push(stream);
                    continue;
                };
                let length = stream.read_u16().await.unwrap();
                let mut packet = vec![0; usize::from(length)];
                stream.read_exact(&mut packet).await.unwrap();
                let query = Message::decode(&packet).unwrap();
                assert!(query.header().recursion_desired);
                let name = query.questions()[0].name().to_vec();
                let records = hosts
                    .iter()
                    .map(|host| Record::new(&name, Record::TYPE_MX).with_ttl(60).with_priority(10).with_rdata(host))
                    .collect();
                let answer = Message::response(query.header(), code)
                    .questions(query.questions().to_vec())
                    .answers(records)
                    .authoritative(true)
                    .build()
                    .unwrap()
                    .encode(None)
                    .unwrap();
                stream.write_u16(answer.len().try_into().unwrap()).await.unwrap();
                stream.write_all(&answer).await.unwrap();
            }
        });
        (port, asked)
    }

    fn memory() -> Cache {
        Cache::from_dyn(Arc::new(Memory::new()))
    }

    fn exchange(denylist: &[&str], port: u16) -> Exchange {
        let denylist: Vec<String> = denylist.iter().map(|host| (*host).to_owned()).collect();
        Exchange { port, ..Exchange::new(&denylist, &["127.0.0.1".to_owned()]) }
    }

    #[utopia_async::test]
    async fn denies_a_listed_mail_server_and_its_subdomains() {
        let (port, _) = resolver(RCODE_NOERROR, Some(vec!["own.example.com", "MX1.Generator.example"])).await;
        for (denylist, denied) in [
            (vec!["generator.example"], true),
            (vec![" MX1.generator.example. "], true),
            (vec!["other.example", "own.example.com"], true),
            (vec!["mx2.generator.example"], false),
            (vec!["erator.example"], false),
            (vec!["", " "], false),
        ] {
            let cache = memory();
            assert_eq!(exchange(&denylist, port).denies(&cache, "a@Example.com").await, denied, "{denylist:?}");
        }
    }

    #[utopia_async::test]
    async fn asks_once_for_a_domain() {
        let (port, asked) = resolver(RCODE_NOERROR, Some(vec!["mx.example.org"])).await;
        let cache = memory();
        assert!(!exchange(&["mx.example.net"], port).denies(&cache, "a@example.com").await);
        // The servers are what is cached, so a server denied since is denied at once.
        assert!(exchange(&["mx.example.org"], port).denies(&cache, "b@EXAMPLE.com").await);
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[utopia_async::test]
    async fn asks_nothing_without_a_deny_list_or_domain() {
        let (port, asked) = resolver(RCODE_NOERROR, Some(vec!["mx.example.org"])).await;
        let cache = memory();
        assert!(!exchange(&[], port).denies(&cache, "a@example.com").await);
        assert!(!exchange(&["mx.example.org"], port).denies(&cache, "example.com").await);
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    #[utopia_async::test]
    async fn a_failed_lookup_denies_nothing_and_is_asked_again() {
        let (port, asked) = resolver(2, Some(vec!["mx.example.org"])).await;
        let cache = memory();
        for _ in 0..2 {
            assert!(!exchange(&["mx.example.org"], port).denies(&cache, "a@example.com").await);
        }
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[utopia_async::test]
    async fn a_silent_resolver_holds_up_no_longer_than_the_timeout() {
        let (port, _) = resolver(RCODE_NOERROR, None).await;
        let start = Instant::now();
        assert!(!exchange(&["mx.example.org"], port).denies(&memory(), "a@example.com").await);
        assert!(start.elapsed() < TIMEOUT * 2, "{:?}", start.elapsed());
    }
}
