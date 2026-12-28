//! SMTP email transport backed by [`utopia_smtp::Client`], with multi-host failover,
//! checked-IP pinning, and optional kept-alive session pooling.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use utopia_smtp::{
    Address, Attachment as SmtpAttachment, Authenticator, Client, Encryption, Error as SmtpError, Message, Target,
    Timeouts, Tls,
};

use crate::mail::{Mail, Recipient};
use crate::mailer::{DeliveryFailure, DeliveryStatus, RecipientOutcome, SendOutcome, Transport, TransportError};

/// Maximum total raw attachment size allowed by the SMTP transport (25 MiB).
const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;
const DEFAULT_PING_THRESHOLD: Duration = Duration::from_secs(30);
const DEFAULT_RESTART_THRESHOLD: u64 = 100;
const DEFAULT_MAX_IDLE: usize = 16;

/// Configuration for [`SmtpTransport`].
///
/// Redacts `password` in [`fmt::Debug`].
#[derive(Clone)]
pub struct SmtpConfig {
    /// Semicolon-separated host list (`host`, `tls://host:587`, `ssl://[::1]:465`).
    pub host: String,
    /// Default TCP port used when an entry in `host` omits `:port`.
    pub port: u16,
    /// Optional SASL username (empty disables authentication).
    pub username: String,
    /// Optional SASL password (redacted in `Debug`).
    pub password: String,
    /// Default transport security mode: `""`, `"ssl"`, or `"tls"`.
    pub secure: String,
    /// Enable opportunistic `STARTTLS` when `secure` is `""`.
    pub auto_tls: bool,
    /// `X-Mailer` header value (omitted if empty or already set in `Mail::headers`).
    pub x_mailer: String,
    /// Reuse authenticated SMTP sessions across sends when `true`.
    pub keep_alive: bool,
    /// Maximum idle connections retained in the keep-alive pool.
    pub max_idle: usize,
    /// Idle age after which a pooled session is checked with `NOOP` before reuse.
    pub ping_threshold: Duration,
    /// Maximum transactions on one pooled session before rotating it.
    pub restart_threshold: u64,
    /// Socket connect/read/write timeouts.
    pub timeouts: Timeouts,
    /// Optional map of pre-verified host -> IP address (e.g. from an SSRF DNS check).
    /// When non-empty, the transport dials the verified IP while verifying TLS against the host.
    pub addresses: HashMap<String, IpAddr>,
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &"<redacted>")
            .field("port", &self.port)
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .field("secure", &self.secure)
            .field("auto_tls", &self.auto_tls)
            .field("x_mailer", &"<redacted>")
            .field("keep_alive", &self.keep_alive)
            .field("max_idle", &self.max_idle)
            .field("ping_threshold", &self.ping_threshold)
            .field("restart_threshold", &self.restart_threshold)
            .field("timeouts", &self.timeouts)
            .field("addresses", &"<redacted>")
            .finish()
    }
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
            max_idle: DEFAULT_MAX_IDLE,
            ping_threshold: DEFAULT_PING_THRESHOLD,
            restart_threshold: DEFAULT_RESTART_THRESHOLD,
            timeouts: Timeouts::default(),
            addresses: HashMap::new(),
        }
    }
}

/// SMTP [`Transport`] built on [`utopia_smtp`].
pub struct SmtpTransport {
    config: SmtpConfig,
    idle: Mutex<Vec<Client>>,
}

impl fmt::Debug for SmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let idle_len = self.idle.lock().unwrap_or_else(|e| e.into_inner()).len();
        f.debug_struct("SmtpTransport").field("config", &self.config).field("idle_sessions", &idle_len).finish()
    }
}

impl SmtpTransport {
    /// Construct an [`SmtpTransport`] from `config`.
    pub fn new(config: SmtpConfig) -> Self {
        Self { config, idle: Mutex::new(Vec::new()) }
    }

    /// Borrow the active [`SmtpConfig`].
    pub fn config(&self) -> &SmtpConfig {
        &self.config
    }

    /// Gracefully send `QUIT` and close every idle pooled session.
    pub async fn close(&self) {
        let clients = {
            let mut guard = self.idle.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *guard)
        };
        for mut client in clients {
            client.close().await;
        }
    }

    fn pop_idle(&self) -> Option<Client> {
        self.idle.lock().unwrap_or_else(|e| e.into_inner()).pop()
    }

    async fn push_idle(&self, mut client: Client) {
        if !self.config.keep_alive || !client.is_ready() || self.config.max_idle == 0 {
            client.close().await;
            return;
        }
        let overflow = {
            let mut guard = self.idle.lock().unwrap_or_else(|e| e.into_inner());
            if guard.len() < self.config.max_idle {
                guard.push(client);
                None
            } else {
                Some(client)
            }
        };
        if let Some(mut extra) = overflow {
            extra.close().await;
        }
    }

    async fn deliver(
        &self,
        mail: &Mail,
        message: &Message,
        allow_stale_retry: bool,
    ) -> Result<SendOutcome, TransportError> {
        // On a stale-socket retry (`!allow_stale_retry`), bypass the pool and dial fresh directly.
        let maybe_client = if self.config.keep_alive && allow_stale_retry { self.pop_idle() } else { None };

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
                self.push_idle(client).await;

                let mut outcomes = Vec::with_capacity(result.accepted.len() + result.rejected.len());
                for recipient in &result.accepted {
                    outcomes.push(RecipientOutcome {
                        recipient: recipient.clone(),
                        status: DeliveryStatus::Success,
                        error: None,
                        code: None,
                        permanent: false,
                    });
                }
                for (recipient, reply) in &result.rejected {
                    outcomes.push(RecipientOutcome {
                        recipient: recipient.clone(),
                        status: DeliveryStatus::Failed,
                        error: Some("SMTP recipient rejected".into()),
                        code: Some(reply.code),
                        permanent: reply.outcome() == Some(utopia_smtp::Outcome::Permanent),
                    });
                }

                if outcomes.is_empty() {
                    return Ok(SendOutcome::success_for(mail));
                }

                Ok(SendOutcome { delivered: result.accepted.len(), results: outcomes })
            }
            Err(err) => {
                let stale = allow_stale_retry && reused && err.is_stale_pre_dot();
                let reusable_tx = self.config.keep_alive
                    && !stale
                    && matches!(
                        err,
                        SmtpError::Transaction { ref reply, .. } if reply.code != 421
                    )
                    && client.is_ready();

                if reusable_tx {
                    if client.reset().await.is_ok() {
                        self.push_idle(client).await;
                    } else {
                        client.close().await;
                    }
                } else {
                    client.close().await;
                }

                if stale {
                    return Box::pin(self.deliver(mail, message, false)).await;
                }
                Err(map_smtp_error(err))
            }
        }
    }
}

#[async_trait]
impl Transport for SmtpTransport {
    fn name(&self) -> &'static str {
        "smtp"
    }

    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        let attachment_bytes = mail.attachment_bytes();
        if attachment_bytes > MAX_ATTACHMENT_BYTES {
            return Err(TransportError::Rejected(format!(
                "Total attachment size ({attachment_bytes} bytes) exceeds {MAX_ATTACHMENT_BYTES} bytes"
            )));
        }

        let message = to_smtp_message(mail, &self.config.x_mailer)
            .map_err(|_| TransportError::Rejected("Invalid SMTP message".into()))?;

        self.deliver(mail, &message, true).await
    }
}

fn map_smtp_error(err: SmtpError) -> TransportError {
    match err {
        SmtpError::Unconfirmed(_) => TransportError::Unconfirmed("SMTP delivery unconfirmed".into()),
        SmtpError::Message(_) => TransportError::Rejected("Invalid SMTP message".into()),
        other => {
            TransportError::Delivery(DeliveryFailure::new("SMTP delivery failed", other.is_permanent(), other.code()))
        }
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
    Address::new(r.email.clone(), r.name.clone())
}

fn to_smtp_message(mail: &Mail, x_mailer: &str) -> Result<Message, SmtpError> {
    let from = to_smtp_address(&mail.from)?;
    let to = mail.to.iter().map(to_smtp_address).collect::<Result<Vec<_>, _>>()?;
    let cc = mail.cc.iter().map(to_smtp_address).collect::<Result<Vec<_>, _>>()?;
    let bcc = mail.bcc.iter().map(to_smtp_address).collect::<Result<Vec<_>, _>>()?;
    let reply_to = match mail.effective_reply_to() {
        Some(r) => vec![to_smtp_address(r)?],
        None => Vec::new(),
    };
    let attachments = mail
        .attachments
        .iter()
        .map(|a| SmtpAttachment::new(a.content.clone(), a.name.clone(), a.content_type.clone()))
        .collect::<Result<Vec<_>, _>>()?;

    let mut headers: BTreeMap<String, String> = mail.headers.clone();
    let has_x_mailer = headers.keys().any(|k| k.eq_ignore_ascii_case("x-mailer"));
    if !x_mailer.is_empty() && !has_x_mailer {
        headers.insert("X-Mailer".to_owned(), x_mailer.to_owned());
    }

    let mut builder = Message::builder(from)
        .to_many(to)
        .cc_many(cc)
        .bcc_many(bcc)
        .reply_to_many(reply_to)
        .subject(mail.subject.clone())
        .text(mail.plain_text())
        .attachments(attachments)
        .headers(headers);
    if !mail.html.is_empty() {
        builder = builder.html(mail.html.clone());
    }
    builder.build()
}

fn encryption_from_config(secure: &str, auto_tls: bool) -> Result<Encryption, TransportError> {
    match secure {
        "ssl" => Ok(Encryption::Implicit),
        "tls" => Ok(Encryption::StartTls),
        "none" => Ok(Encryption::None),
        "" => Ok(if auto_tls { Encryption::Opportunistic } else { Encryption::None }),
        _ => Err(TransportError::Rejected(
            "Invalid SMTP secure prefix. Must be \"\", \"ssl\", \"tls\" or \"none\"".to_owned(),
        )),
    }
}

async fn dial_first(config: &SmtpConfig) -> Result<Client, TransportError> {
    let default_encryption = encryption_from_config(&config.secure, config.auto_tls)?;
    let hosts = parse_smtp_hosts(&config.host, config.port, default_encryption)
        .map_err(|_| TransportError::Rejected("Invalid SMTP host".into()))?;
    let authenticators = build_authenticators(&config.username, &config.password);
    let domain = local_hostname();

    let mut attempted = false;
    let mut permanent = true;
    let mut code = 0u16;

    for (host, port, encryption) in hosts {
        let target = if !config.addresses.is_empty() {
            match lookup_checked_ip(&config.addresses, &host) {
                Some(ip) => Target::from_checked_ip(&host, port, ip),
                None => {
                    attempted = true;
                    permanent = false;
                    continue;
                }
            }
        } else {
            Target::Host { host: host.clone(), port }
        };

        let tls = Tls::default();

        match Client::connect(&target, &domain, &authenticators, encryption, config.timeouts, &tls).await {
            Ok(client) => return Ok(client),
            Err(err) => {
                attempted = true;
                permanent = permanent && err.is_permanent();
                if code == 0 {
                    code = err.code();
                }
            }
        }
    }

    Err(TransportError::Delivery(DeliveryFailure::new("No SMTP host answered", attempted && permanent, code)))
}

fn lookup_checked_ip(addresses: &HashMap<String, IpAddr>, host: &str) -> Option<IpAddr> {
    let normalized = normalize_host_key(host);
    addresses
        .get(host)
        .or_else(|| addresses.get(&normalized))
        .or_else(|| addresses.iter().find(|(k, _)| normalize_host_key(k) == normalized).map(|(_, ip)| ip))
        .copied()
}

fn normalize_host_key(host: &str) -> String {
    host.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase()
}

fn build_authenticators(username: &str, password: &str) -> Vec<Authenticator> {
    if username.is_empty() || password.is_empty() {
        return Vec::new();
    }
    vec![
        Authenticator::Plain { username: username.to_owned(), password: password.to_owned() },
        Authenticator::Login { username: username.to_owned(), password: password.to_owned() },
    ]
}

/// Parse semicolon-separated host specs (`tls://host:587;ssl://[::1]:465`).
///
/// Returns an error if `raw` contains no non-empty host entries.
pub fn parse_smtp_hosts(
    raw: &str,
    default_port: u16,
    default_encryption: Encryption,
) -> Result<Vec<(String, u16, Encryption)>, String> {
    let mut hosts = Vec::new();
    for entry in raw.split(';') {
        let mut entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let mut encryption = default_encryption;
        if entry.as_bytes().get(..6).is_some_and(|p| p.eq_ignore_ascii_case(b"ssl://")) {
            encryption = Encryption::Implicit;
            entry = &entry[6..];
        } else if entry.as_bytes().get(..6).is_some_and(|p| p.eq_ignore_ascii_case(b"tls://")) {
            encryption = Encryption::StartTls;
            entry = &entry[6..];
        }
        if entry.is_empty() {
            continue;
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
        if !entry.is_empty() {
            hosts.push((entry.to_owned(), port, encryption));
        }
    }
    if hosts.is_empty() {
        return Err("SMTP host must not be empty".to_owned());
    }
    Ok(hosts)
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
    fn parses_multi_host_specs_utf8_safely_and_rejects_empty() {
        let parsed = parse_smtp_hosts(
            "tls://smtp.example.com:587; ssl://[::1]:465; aüüü.example; fallback.local",
            25,
            Encryption::None,
        )
        .unwrap();
        assert_eq!(
            parsed,
            vec![
                ("smtp.example.com".to_owned(), 587, Encryption::StartTls),
                ("[::1]".to_owned(), 465, Encryption::Implicit),
                ("aüüü.example".to_owned(), 25, Encryption::None),
                ("fallback.local".to_owned(), 25, Encryption::None),
            ]
        );
        assert!(parse_smtp_hosts("  ;  ", 25, Encryption::None).is_err());
    }

    #[test]
    fn maps_secure_values_to_encryption() {
        assert_eq!(encryption_from_config("tls", false).unwrap(), Encryption::StartTls);
        assert_eq!(encryption_from_config("ssl", false).unwrap(), Encryption::Implicit);
        assert_eq!(encryption_from_config("none", false).unwrap(), Encryption::None);
        assert_eq!(
            encryption_from_config("none", true).unwrap(),
            Encryption::None,
            "none is plaintext whatever auto TLS says"
        );
        assert_eq!(encryption_from_config("", false).unwrap(), Encryption::None);
        assert_eq!(encryption_from_config("", true).unwrap(), Encryption::Opportunistic);
        assert!(matches!(encryption_from_config("starttls", false), Err(TransportError::Rejected(_))));
        assert!(matches!(encryption_from_config("NONE", false), Err(TransportError::Rejected(_))));
    }

    #[test]
    fn redacts_password_in_debug_and_normalizes_checked_ip_lookup() {
        let mut addresses = HashMap::new();
        addresses.insert("::1".to_owned(), "::1".parse().unwrap());
        addresses.insert("smtp.example.com".to_owned(), "1.2.3.4".parse().unwrap());
        assert_eq!(lookup_checked_ip(&addresses, "[::1]"), Some("::1".parse().unwrap()));
        assert_eq!(lookup_checked_ip(&addresses, "SMTP.EXAMPLE.COM"), Some("1.2.3.4".parse().unwrap()));

        let cfg = SmtpConfig { password: "ultra-secret-smtp-pass".into(), ..SmtpConfig::default() };
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("ultra-secret-smtp-pass"));
        assert!(dbg.contains("<redacted>"));
    }

    #[tokio::test]
    async fn reuses_kept_alive_session_across_sends_and_closes_cleanly() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();

            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            let mut tx = 0usize;
            let mut saw_quit = false;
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
                    saw_quit = true;
                    write.write_all(b"221 Bye\r\n").await.unwrap();
                    break;
                }
            }
            (tx, saw_quit)
        });

        let transport = SmtpTransport::new(SmtpConfig {
            host: "127.0.0.1".into(),
            port,
            keep_alive: true,
            ..SmtpConfig::default()
        });
        let mail = Mail::single(
            Recipient::named("sender@example.test", "Sender"),
            Recipient::named("ada@example.test", "Ada"),
            "Hello",
            "<p>Hello</p>",
        );

        transport.send(&mail).await.unwrap();
        transport.send(&mail).await.unwrap();
        transport.close().await;
        assert_eq!(server.await.unwrap(), (2, true));
    }

    #[tokio::test]
    async fn maps_535_auth_failure_as_permanent_and_post_dot_drop_as_unconfirmed() {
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
                    write.write_all(b"535 5.7.8 private-smtp-reply\r\n").await.unwrap();
                    break;
                }
            }
        });

        let transport = SmtpTransport::new(SmtpConfig {
            host: "127.0.0.1".into(),
            port,
            username: "bad".into(),
            password: "wrong".into(),
            ..SmtpConfig::default()
        });
        let mail = Mail::single(
            Recipient::new("sender@example.test"),
            Recipient::new("ada@example.test"),
            "Hello",
            "<p>Hello</p>",
        );
        let err = transport.send(&mail).await.unwrap_err();
        assert!(matches!(err, TransportError::Delivery(DeliveryFailure { permanent: true, code: 535, .. })));
        assert!(!err.to_string().contains("private-smtp-reply"));
        assert!(!format!("{err:?}").contains("private-smtp-reply"));

        let listener2 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port2 = listener2.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (sock, _) = listener2.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250 mock.local\r\n").await.unwrap();
                } else if line.starts_with("MAIL FROM:") || line.starts_with("RCPT TO:") {
                    write.write_all(b"250 OK\r\n").await.unwrap();
                } else if line == "DATA" {
                    write.write_all(b"354 Go ahead\r\n").await.unwrap();
                    while let Ok(Some(body_line)) = lines.next_line().await {
                        if body_line == "." {
                            break;
                        }
                    }
                    break;
                }
            }
        });
        let transport2 =
            SmtpTransport::new(SmtpConfig { host: "127.0.0.1".into(), port: port2, ..SmtpConfig::default() });
        assert!(matches!(transport2.send(&mail).await, Err(TransportError::Unconfirmed(_))));
    }

    #[tokio::test]
    async fn does_not_retry_reused_session_after_data_write_failure() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(AtomicUsize::new(0));
        let conns_clone = Arc::clone(&connections);

        tokio::spawn(async move {
            while let Ok((sock, _)) = listener.accept().await {
                conns_clone.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let (read, mut write) = sock.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
                    let mut data_seen = 0usize;
                    while let Ok(Some(line)) = lines.next_line().await {
                        if line.starts_with("EHLO ") {
                            write.write_all(b"250 mock.local\r\n").await.unwrap();
                        } else if line.starts_with("MAIL FROM:") || line.starts_with("RCPT TO:") {
                            write.write_all(b"250 OK\r\n").await.unwrap();
                        } else if line == "DATA" {
                            data_seen += 1;
                            write.write_all(b"354 Go ahead\r\n").await.unwrap();
                            if data_seen == 1 {
                                while let Ok(Some(body_line)) = lines.next_line().await {
                                    if body_line == "." {
                                        break;
                                    }
                                }
                                write.write_all(b"250 Queued\r\n").await.unwrap();
                            } else {
                                // Drop on the second (reused) transaction during DATA write.
                                break;
                            }
                        } else if line == "QUIT" {
                            write.write_all(b"221 Bye\r\n").await.unwrap();
                            break;
                        }
                    }
                });
            }
        });

        let transport = SmtpTransport::new(SmtpConfig {
            host: "127.0.0.1".into(),
            port,
            keep_alive: true,
            ..SmtpConfig::default()
        });
        let small = Mail::single(
            Recipient::new("sender@example.test"),
            Recipient::new("ada@example.test"),
            "First",
            "<p>First</p>",
        );
        transport.send(&small).await.unwrap();

        let big = Mail::single(
            Recipient::new("sender@example.test"),
            Recipient::new("ada@example.test"),
            "Second",
            format!("<p>{}</p>", "B".repeat(2 * 1024 * 1024)),
        );
        let err = transport.send(&big).await.unwrap_err();
        assert!(matches!(err, TransportError::Unconfirmed(_)));
        assert_eq!(
            connections.load(Ordering::SeqCst),
            1,
            "must not dial a second connection to retry an unconfirmed DATA write"
        );
    }
}
