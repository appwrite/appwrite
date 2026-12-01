//! SMTP email provider backed by [`utopia_smtp::Client`], with multi-host failover,
//! checked-IP pinning, and optional kept-alive session pooling.

use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Mutex;
use utopia_smtp::{
    Address, Attachment as SmtpAttachment, Authenticator, Client, Encryption, Error as SmtpError, Message, Target,
    Timeouts, Tls,
};

use crate::message::{Email, Recipient};
use crate::provider::{DeliveryFailure, DeliveryStatus, Provider, ProviderError, RecipientOutcome, SendOutcome};

/// Maximum total raw attachment size allowed by the SMTP provider (25 MiB).
const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;
const DEFAULT_PING_THRESHOLD: Duration = Duration::from_secs(30);
const DEFAULT_RESTART_THRESHOLD: u64 = 100;

/// Configuration for [`SmtpProvider`].
#[derive(Debug, Clone)]
pub struct SmtpConfig {
    /// Semicolon-separated host list (`host`, `tls://host:587`, `ssl://[::1]:465`).
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    /// `""`, `"ssl"`, or `"tls"`.
    pub secure: String,
    pub auto_tls: bool,
    /// `X-Mailer` header value (omitted if empty or already set in `Email::headers`).
    pub x_mailer: String,
    /// Reuse authenticated SMTP sessions across sends when true.
    pub keep_alive: bool,
    pub ping_threshold: Duration,
    pub restart_threshold: u64,
    pub timeouts: Timeouts,
    /// Optional map of pre-verified host -> IP address (e.g. from an SSRF DNS check).
    /// When non-empty, the provider dials the verified IP while verifying TLS against the host.
    pub addresses: HashMap<String, IpAddr>,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 25,
            username: String::new(),
            password: String::new(),
            secure: String::new(),
            auto_tls: false,
            x_mailer: "Utopia Mailer".to_owned(),
            keep_alive: false,
            ping_threshold: DEFAULT_PING_THRESHOLD,
            restart_threshold: DEFAULT_RESTART_THRESHOLD,
            timeouts: Timeouts::default(),
            addresses: HashMap::new(),
        }
    }
}

/// SMTP [`Provider`] built on [`utopia_smtp`].
pub struct SmtpProvider {
    config: SmtpConfig,
    idle: Mutex<Vec<Client>>,
}

impl SmtpProvider {
    pub fn new(config: SmtpConfig) -> Self {
        Self { config, idle: Mutex::new(Vec::new()) }
    }

    pub fn config(&self) -> &SmtpConfig {
        &self.config
    }

    async fn deliver(
        &self,
        email: &Email,
        message: &Message,
        allow_stale_retry: bool,
    ) -> Result<SendOutcome, DeliveryFailure> {
        let maybe_client = if self.config.keep_alive {
            let mut guard = self.idle.lock().await;
            guard.pop()
        } else {
            None
        };

        let mut reused = false;
        let mut client = if let Some(mut existing) = maybe_client {
            if is_reusable(&mut existing, &self.config).await {
                reused = true;
                existing
            } else {
                existing.close().await;
                dial_first(&self.config).await?
            }
        } else {
            dial_first(&self.config).await?
        };

        match client.send(message).await {
            Ok(result) => {
                if self.config.keep_alive && client.is_ready() {
                    let mut guard = self.idle.lock().await;
                    guard.push(client);
                } else {
                    client.close().await;
                }

                let mut outcomes = Vec::with_capacity(result.accepted.len() + result.rejected.len());
                for recipient in &result.accepted {
                    outcomes.push(RecipientOutcome {
                        recipient: recipient.clone(),
                        status: DeliveryStatus::Success,
                        error: None,
                    });
                }
                for (recipient, reply) in &result.rejected {
                    outcomes.push(RecipientOutcome {
                        recipient: recipient.clone(),
                        status: DeliveryStatus::Failed,
                        error: Some(reply.to_string()),
                    });
                }

                // Preserve expected recipient count if accepted/rejected were empty (shouldn't happen).
                if outcomes.is_empty() {
                    return Ok(SendOutcome::success_for(email));
                }

                Ok(SendOutcome { delivered: result.accepted.len(), results: outcomes })
            }
            Err(err) => {
                let keep = self.config.keep_alive
                    && matches!(
                        err,
                        SmtpError::Transaction { ref reply, .. } if reply.code != 421
                    )
                    && client.is_ready();
                let stale = allow_stale_retry && reused && err.is_stale_pre_dot();
                if keep && !stale {
                    let mut guard = self.idle.lock().await;
                    guard.push(client);
                } else {
                    client.close().await;
                }
                if stale {
                    return Box::pin(self.deliver(email, message, false)).await;
                }
                Err(DeliveryFailure::new(err.to_string(), err.is_permanent(), err.code()))
            }
        }
    }
}

#[async_trait]
impl Provider for SmtpProvider {
    fn name(&self) -> &'static str {
        "smtp"
    }

    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError> {
        let attachment_bytes = email.attachment_bytes();
        if attachment_bytes > MAX_ATTACHMENT_BYTES {
            return Err(ProviderError::Delivery(DeliveryFailure::new(
                format!("Total attachment size exceeds {MAX_ATTACHMENT_BYTES} bytes"),
                false,
                0,
            )));
        }

        let message = to_smtp_message(email, &self.config.x_mailer)
            .map_err(|e| ProviderError::Delivery(DeliveryFailure::new(e.to_string(), false, 0)))?;

        self.deliver(email, &message, true).await.map_err(ProviderError::Delivery)
    }
}

async fn is_reusable(client: &mut Client, config: &SmtpConfig) -> bool {
    if !client.is_ready() || client.transactions() >= config.restart_threshold {
        return false;
    }
    if client.idle() <= config.ping_threshold {
        return true;
    }
    client.ping().await
}

fn to_smtp_address(r: &Recipient) -> Result<Address, SmtpError> {
    let name = if r.name.is_empty() || r.name == "0" { String::new() } else { r.name.clone() };
    Address::new(r.email.clone(), name)
}

fn to_smtp_message(email: &Email, x_mailer: &str) -> Result<Message, SmtpError> {
    let from = to_smtp_address(&email.from)?;
    let to = email.to.iter().map(to_smtp_address).collect::<Result<Vec<_>, _>>()?;
    let cc = email.cc.iter().map(to_smtp_address).collect::<Result<Vec<_>, _>>()?;
    let bcc = email.bcc.iter().map(to_smtp_address).collect::<Result<Vec<_>, _>>()?;
    let reply_to = match email.effective_reply_to() {
        Some(r) => vec![to_smtp_address(r)?],
        None => Vec::new(),
    };
    let attachments = email
        .attachments
        .iter()
        .map(|a| SmtpAttachment::from_bytes(a.content.clone(), a.name.clone(), a.content_type.clone()))
        .collect();

    let mut headers: BTreeMap<String, String> = email.headers.clone();
    let has_x_mailer = headers.keys().any(|k| k.eq_ignore_ascii_case("x-mailer"));
    if !x_mailer.is_empty() && !has_x_mailer {
        headers.insert("X-Mailer".to_owned(), x_mailer.to_owned());
    }

    let text = email.plain_text();
    let html = if email.html.is_empty() { None } else { Some(email.html.clone()) };
    let text = if text.is_empty() && html.is_some() { Some(String::new()) } else { Some(text) };

    Message::new(from, to, cc, bcc, reply_to, email.subject.clone(), text, html, attachments, headers)
}

fn encryption_from_config(secure: &str, auto_tls: bool) -> Result<Encryption, DeliveryFailure> {
    match secure {
        "ssl" => Ok(Encryption::Implicit),
        "tls" => Ok(Encryption::StartTls),
        "" => Ok(if auto_tls { Encryption::Opportunistic } else { Encryption::None }),
        _ => Err(DeliveryFailure::new("Invalid SMTP secure prefix. Must be \"\", \"ssl\" or \"tls\"", false, 0)),
    }
}

async fn dial_first(config: &SmtpConfig) -> Result<Client, DeliveryFailure> {
    let default_encryption = encryption_from_config(&config.secure, config.auto_tls)?;
    let hosts = parse_smtp_hosts(&config.host, config.port, default_encryption);
    let authenticators = build_authenticators(&config.username, &config.password);
    let domain = local_hostname();

    let mut failures = Vec::new();
    let mut permanent = true;
    let mut code = 0u16;

    for (host, port, encryption) in hosts {
        let target = if !config.addresses.is_empty() {
            match config.addresses.get(&host) {
                Some(&ip) => Target::from_checked_ip(&host, port, ip),
                None => {
                    failures.push(format!("{host}:{port} (no checked address)"));
                    permanent = false;
                    continue;
                }
            }
        } else {
            Target::Host { host: host.clone(), port }
        };

        let tls = Tls { peer_name: Some(host.trim_matches(|c| c == '[' || c == ']').to_owned()) };

        match Client::connect(&target, &domain, &authenticators, encryption, config.timeouts, &tls).await {
            Ok(client) => return Ok(client),
            Err(err) => {
                failures.push(format!("{host}:{port} ({err})"));
                permanent = permanent && err.is_permanent();
                if code == 0 {
                    code = err.code();
                }
            }
        }
    }

    Err(DeliveryFailure::new(
        format!("No SMTP host answered: {}", failures.join("; ")),
        !failures.is_empty() && permanent,
        code,
    ))
}

/// Literal `"0"` is treated as empty credential, matching `Utopia\Messaging\Adapter\Email\SMTP`.
fn build_authenticators(username: &str, password: &str) -> Vec<Authenticator> {
    if matches!(username, "" | "0") || matches!(password, "" | "0") {
        return Vec::new();
    }
    vec![
        Authenticator::Plain { username: username.to_owned(), password: password.to_owned() },
        Authenticator::Login { username: username.to_owned(), password: password.to_owned() },
    ]
}

/// Parse semicolon-separated host specs (`tls://host:587;ssl://[::1]:465`).
pub fn parse_smtp_hosts(
    raw: &str,
    default_port: u16,
    default_encryption: Encryption,
) -> Vec<(String, u16, Encryption)> {
    let mut hosts = Vec::new();
    for entry in raw.split(';') {
        let mut entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let mut encryption = default_encryption;
        if entry.len() >= 6 {
            let prefix = &entry[..6];
            if prefix.eq_ignore_ascii_case("ssl://") {
                encryption = Encryption::Implicit;
                entry = &entry[6..];
            } else if prefix.eq_ignore_ascii_case("tls://") {
                encryption = Encryption::StartTls;
                entry = &entry[6..];
            }
        }
        let mut port = default_port;
        if let Some(sep) = entry.rfind(':') {
            let port_part = &entry[sep + 1..];
            if !port_part.is_empty() && port_part.bytes().all(|b| b.is_ascii_digit()) {
                let name = &entry[..sep];
                if ((name.starts_with('[') && name.ends_with(']')) || !name.contains(':'))
                    && let Ok(parsed) = port_part.parse::<u16>()
                {
                    entry = name;
                    port = parsed;
                }
            }
        }
        hosts.push((entry.to_owned(), port, encryption));
    }
    if hosts.is_empty() {
        hosts.push((raw.to_owned(), default_port, default_encryption));
    }
    hosts
}

fn local_hostname() -> String {
    let raw = std::env::var("HOSTNAME").unwrap_or_else(|_| "localhost.localdomain".to_owned());
    let cleaned: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect();
    if cleaned.is_empty() { "localhost.localdomain".to_owned() } else { cleaned }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn parses_multi_host_specs_with_schemes_and_ipv6() {
        let parsed =
            parse_smtp_hosts("tls://smtp.example.com:587; ssl://[::1]:465; fallback.local", 25, Encryption::None);
        assert_eq!(
            parsed,
            vec![
                ("smtp.example.com".to_owned(), 587, Encryption::StartTls),
                ("[::1]".to_owned(), 465, Encryption::Implicit),
                ("fallback.local".to_owned(), 25, Encryption::None),
            ]
        );
    }

    #[tokio::test]
    async fn reuses_kept_alive_session_across_sends() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();

            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            let mut tx = 0usize;
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250-mock.local\r\n250 SMTPUTF8\r\n").await.unwrap();
                } else if line.starts_with("MAIL FROM:") || line.starts_with("RCPT TO:") {
                    write.write_all(b"250 OK\r\n").await.unwrap();
                } else if line == "DATA" {
                    write.write_all(b"354 Go ahead\r\n").await.unwrap();
                    while let Ok(Some(body_line)) = lines.next_line().await {
                        if body_line == "." {
                            break;
                        }
                    }
                    tx += 1;
                    write.write_all(b"250 Queued\r\n").await.unwrap();
                } else if line == "QUIT" {
                    write.write_all(b"221 Bye\r\n").await.unwrap();
                    break;
                }
            }
            tx
        });

        let provider =
            SmtpProvider::new(SmtpConfig { host: "127.0.0.1".into(), port, keep_alive: true, ..SmtpConfig::default() });
        let email = Email::single(
            Recipient::named("sender@example.test", "Sender"),
            Recipient::named("ada@example.test", "Ada"),
            "Hello",
            "<p>Hello</p>",
        );

        provider.send(&email).await.unwrap();
        provider.send(&email).await.unwrap();
        drop(provider);
        assert_eq!(server.await.unwrap(), 2);
    }

    #[tokio::test]
    async fn maps_535_auth_failure_as_permanent_with_code() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();

            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250-mock.local\r\n250 AUTH PLAIN\r\n").await.unwrap();
                } else if line.starts_with("AUTH PLAIN ") {
                    write.write_all(b"535 5.7.8 Authentication credentials invalid\r\n").await.unwrap();
                    break;
                }
            }
        });

        let provider = SmtpProvider::new(SmtpConfig {
            host: "127.0.0.1".into(),
            port,
            username: "bad".into(),
            password: "wrong".into(),
            ..SmtpConfig::default()
        });
        let email = Email::single(
            Recipient::new("sender@example.test"),
            Recipient::new("ada@example.test"),
            "Hello",
            "<p>Hello</p>",
        );

        let err = provider.send(&email).await.unwrap_err();
        assert!(matches!(err, ProviderError::Delivery(DeliveryFailure { permanent: true, code: 535, .. })));
    }
}
