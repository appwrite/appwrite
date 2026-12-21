//! Async RFC 5321 SMTP client (`Client`), mirroring `Utopia\SMTP\Client`.

use std::collections::BTreeMap;
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader, ReadBuf};
use tokio::net::TcpStream;
use tokio::time::{Instant as TokioInstant, timeout, timeout_at};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::address::Envelope;
use crate::error::{Error, Result};
use crate::mime::Message;
use crate::reply::{Capabilities, Reply};

const MAX_LINES: usize = 128;
const MAX_LINE_BYTES: usize = 4096;
/// RFC 5321 §4.5.3.1.4 maximum command line length including `<CRLF>`.
const MAX_COMMAND_LINE_BYTES: usize = 512;

/// Transport encryption mode (`Utopia\SMTP\Encryption`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    /// Plaintext SMTP without `STARTTLS`.
    None,
    /// Upgrade via `STARTTLS` if advertised; never sends `AUTH` over plaintext if downgraded.
    Opportunistic,
    /// Require `STARTTLS` before authentication or sending.
    StartTls,
    /// Implicit TLS immediately after TCP connect (SMTPS, typically port 465).
    Implicit,
}

/// Socket timeouts (`Utopia\SMTP\Timeouts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Timeout for TCP dial and TLS handshake.
    pub connect: Duration,
    /// Total deadline for reading one complete SMTP reply.
    pub read: Duration,
    /// Timeout for writing and flushing a command or message body.
    pub write: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self { connect: Duration::from_secs(10), read: Duration::from_secs(30), write: Duration::from_secs(30) }
    }
}

/// TLS verification options (`Utopia\SMTP\Tls`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tls {
    /// Optional override for the expected TLS server name / SNI. When `None`, the target's
    /// hostname (or `Target::Address::peer_name`) is verified.
    pub peer_name: Option<String>,
}

/// SASL authenticator (`Utopia\SMTP\Auth\{Plain,Login}`).
///
/// Redacts `password` in [`fmt::Debug`] output.
#[derive(Clone, PartialEq, Eq)]
pub enum Authenticator {
    /// RFC 4616 `AUTH PLAIN`.
    Plain {
        /// SASL authentication identity.
        username: String,
        /// SASL password (redacted in `Debug`).
        password: String,
    },
    /// Legacy `AUTH LOGIN`.
    Login {
        /// SASL username.
        username: String,
        /// SASL password (redacted in `Debug`).
        password: String,
    },
}

impl fmt::Debug for Authenticator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain { username, .. } => f
                .debug_struct("Authenticator::Plain")
                .field("username", username)
                .field("password", &"<redacted>")
                .finish(),
            Self::Login { username, .. } => f
                .debug_struct("Authenticator::Login")
                .field("username", username)
                .field("password", &"<redacted>")
                .finish(),
        }
    }
}

/// Connection target: either a hostname + port or a pre-resolved IP + port with hostname for TLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Resolve and dial `host:port`.
    Host {
        /// DNS hostname or IP literal.
        host: String,
        /// TCP port.
        port: u16,
    },
    /// Dial `address` directly while verifying TLS certificates against `peer_name`.
    Address {
        /// Pre-resolved socket address.
        address: SocketAddr,
        /// Expected TLS SNI / certificate hostname.
        peer_name: String,
    },
}

impl Target {
    /// Hostname used for TLS SNI and certificate verification.
    pub fn peer_name(&self) -> &str {
        match self {
            Self::Host { host, .. } => host.trim_matches(|c| c == '[' || c == ']'),
            Self::Address { peer_name, .. } => peer_name.trim_matches(|c| c == '[' || c == ']'),
        }
    }

    /// Human-readable target label for error diagnostics.
    pub fn display(&self) -> String {
        match self {
            Self::Host { host, port } => format!("{host}:{port}"),
            Self::Address { address, .. } => address.to_string(),
        }
    }

    /// Convenience constructor for dialing an SSRF-checked IP while verifying TLS against `host`.
    pub fn from_checked_ip(host: &str, port: u16, ip: IpAddr) -> Self {
        Self::Address {
            address: SocketAddr::new(ip, port),
            peer_name: host.trim_matches(|c| c == '[' || c == ']').to_owned(),
        }
    }
}

/// Result of one SMTP transaction (`Utopia\SMTP\Result`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendResult {
    /// Optional server queue/message identifier extracted from the final `250` reply.
    pub message_id: Option<String>,
    /// Recipients accepted by `RCPT TO`.
    pub accepted: Vec<String>,
    /// Recipients refused by `RCPT TO` while at least one other recipient was accepted.
    pub rejected: BTreeMap<String, Reply>,
}

enum Transport {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Transport {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Transport {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_flush(cx),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

/// One RFC 5321 SMTP session (`Utopia\SMTP\Client`).
pub struct Client {
    stream: Option<BufReader<Transport>>,
    capabilities: Capabilities,
    timeouts: Timeouts,
    ready: bool,
    is_tls: bool,
    transactions: u64,
    last_reply: Instant,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("ready", &self.ready)
            .field("is_tls", &self.is_tls)
            .field("transactions", &self.transactions)
            .field("capabilities", &self.capabilities)
            .finish()
    }
}

impl Client {
    /// Open and negotiate a session (banner, `EHLO`/`HELO`, optional `STARTTLS`/implicit TLS,
    /// and optional SASL authentication).
    pub async fn connect(
        target: &Target,
        domain: &str,
        authenticators: &[Authenticator],
        encryption: Encryption,
        timeouts: Timeouts,
        tls: &Tls,
    ) -> Result<Self> {
        validate_ehlo_domain(domain)?;
        let peer_name = tls.peer_name.as_deref().unwrap_or_else(|| target.peer_name());
        let tcp = match target {
            Target::Host { host, port } => {
                let name = host.trim_matches(|c| c == '[' || c == ']');
                timeout(timeouts.connect, TcpStream::connect((name, *port))).await
            }
            Target::Address { address, .. } => timeout(timeouts.connect, TcpStream::connect(*address)).await,
        }
        .map_err(|_| Error::Timeout(format!("Connection to {} timed out", target.display())))?
        .map_err(|e| Error::Connection(format!("Connection to {} failed: {e}", target.display())))?;

        let (transport, is_tls) = if encryption == Encryption::Implicit {
            let tls_stream = tls_handshake(tcp, peer_name, timeouts.connect).await?;
            (Transport::Tls(Box::new(tls_stream)), true)
        } else {
            (Transport::Plain(tcp), false)
        };

        let mut client = Self {
            stream: Some(BufReader::new(transport)),
            capabilities: Capabilities::none(),
            timeouts,
            ready: false,
            is_tls,
            transactions: 0,
            last_reply: Instant::now(),
        };

        client.expect(&[220]).await?;
        client.hello(domain).await?;
        client.secure(domain, peer_name, encryption).await?;
        client.authenticate(authenticators, encryption).await?;
        client.ready = true;
        Ok(client)
    }

    /// Capabilities advertised by the server in the most recent `EHLO`.
    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    /// Whether the session is open, negotiated, and ready for mail transactions.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    /// Whether the underlying transport is currently protected by TLS.
    pub fn is_tls(&self) -> bool {
        self.is_tls
    }

    /// Number of completed `DATA` transactions on this session.
    pub fn transactions(&self) -> u64 {
        self.transactions
    }

    /// Time elapsed since the last reply from the server (or [`Duration::MAX`] if not ready).
    pub fn idle(&self) -> Duration {
        if !self.ready {
            return Duration::MAX;
        }
        self.last_reply.elapsed()
    }

    /// Serialize and deliver a [`Message`].
    pub async fn send(&mut self, message: &Message) -> Result<SendResult> {
        let envelope = Envelope::from_message(message)?;
        let raw = message.to_bytes()?;
        self.send_raw(&envelope, &raw).await
    }

    /// Deliver raw RFC 5322 wire bytes using an explicit [`Envelope`].
    ///
    /// Rejects bare `\r` or bare `\n` per RFC 5321 §2.3.8 to prevent SMTP smuggling.
    pub async fn send_raw(&mut self, envelope: &Envelope, content: &[u8]) -> Result<SendResult> {
        if !self.ready {
            return Err(Error::Connection("SMTP session is not ready".into()));
        }

        validate_crlf_only(content)?;

        if envelope.is_international() && !self.capabilities.has("SMTPUTF8") {
            return Err(Error::Capability("The server does not support SMTPUTF8".into()));
        }

        let stuffed = dot_stuff(content);
        // Wire size excluding the final `<CRLF>.<CRLF>` (or `.<CRLF>` for empty content).
        let wire_size = stuffed.len().saturating_sub(3);
        if let Some(max_size) = self.capabilities.max_size()
            && wire_size > max_size
        {
            return Err(Error::Capability(format!("Message size {wire_size} exceeds server limit {max_size}")));
        }

        let mut mail_from = format!("MAIL FROM:<{}>", envelope.sender());
        if self.capabilities.has("SIZE") {
            mail_from.push_str(&format!(" SIZE={wire_size}"));
        }
        if envelope.is_international() {
            mail_from.push_str(" SMTPUTF8");
        }
        self.command(&mail_from, &[250]).await?;

        let mut accepted = Vec::new();
        let mut rejected = BTreeMap::new();
        let mut first_refusal: Option<Reply> = None;

        for recipient in envelope.recipients() {
            match self.command(&format!("RCPT TO:<{recipient}>"), &[250, 251]).await {
                Ok(_) => accepted.push(recipient.clone()),
                Err(Error::Transaction { reply, .. }) => {
                    if !self.ready {
                        return Err(Error::Transaction { message: reply.to_string(), reply, rejected });
                    }
                    if first_refusal.is_none() {
                        first_refusal = Some(reply.clone());
                    }
                    rejected.insert(recipient.clone(), reply);
                }
                Err(other) => return Err(other),
            }
        }

        if accepted.is_empty()
            && let Some(refusal) = first_refusal
        {
            self.reset_or_discard().await;
            return Err(Error::Transaction { message: refusal.to_string(), reply: refusal, rejected });
        }

        if let Err(err) = self.command("DATA", &[354]).await {
            if self.ready && matches!(err, Error::Transaction { ref reply, .. } if reply.code != 421) {
                self.reset_or_discard().await;
            }
            return Err(err);
        }

        // `stuffed` includes the terminating `.\r\n`: any write/flush error here is ambiguous
        // because the peer may already have received the terminator and queued the message.
        if let Err(err) = self.write_all(&stuffed).await {
            self.discard();
            return Err(Error::Unconfirmed(err.to_string()));
        }

        // The terminating dot is written: a missing reply, timeout, or 421 is Unconfirmed.
        let reply = match self.expect(&[250]).await {
            Ok(reply) => reply,
            Err(Error::Transaction { reply, .. }) if reply.code == 421 => {
                return Err(Error::Unconfirmed(reply.to_string()));
            }
            Err(Error::Connection(msg)) | Err(Error::Protocol(msg)) | Err(Error::Timeout(msg)) => {
                return Err(Error::Unconfirmed(msg));
            }
            Err(other) => return Err(other),
        };

        self.transactions += 1;
        Ok(SendResult { message_id: extract_queue_id(&reply), accepted, rejected })
    }

    /// Send `NOOP` and require `250`.
    pub async fn noop(&mut self) -> Result<()> {
        self.command("NOOP", &[250]).await.map(|_| ())
    }

    /// Check liveness with `NOOP`, discarding the session if it fails.
    pub async fn ping(&mut self) -> bool {
        if !self.ready {
            return false;
        }
        if self.noop().await.is_ok() {
            true
        } else {
            self.discard();
            false
        }
    }

    /// Send `RSET` to abort any in-progress mail transaction.
    pub async fn reset(&mut self) -> Result<()> {
        self.command("RSET", &[250]).await.map(|_| ())
    }

    /// Send `QUIT` (best-effort) and close the underlying transport.
    pub async fn close(&mut self) {
        if self.ready {
            let _ = self.command("QUIT", &[221]).await;
        }
        self.discard();
    }

    async fn reset_or_discard(&mut self) {
        if self.ready && self.reset().await.is_err() {
            self.discard();
        }
    }

    async fn hello(&mut self, domain: &str) -> Result<()> {
        match self.command(&format!("EHLO {domain}"), &[250]).await {
            Ok(reply) => {
                self.capabilities = Capabilities::from_reply(&reply);
                Ok(())
            }
            Err(Error::Transaction { reply, .. }) if reply.code >= 500 => {
                self.command(&format!("HELO {domain}"), &[250]).await?;
                self.capabilities = Capabilities::none();
                Ok(())
            }
            Err(err) => Err(err),
        }
    }

    async fn secure(&mut self, domain: &str, peer_name: &str, mode: Encryption) -> Result<()> {
        if self.is_tls || mode == Encryption::None {
            return Ok(());
        }
        if !self.capabilities.has("STARTTLS") {
            if mode == Encryption::StartTls {
                return Err(Error::Capability("The server does not offer STARTTLS".into()));
            }
            return Ok(());
        }

        self.command("STARTTLS", &[220]).await?;
        let reader = self.stream.take().ok_or_else(|| Error::Connection("Stream closed".into()))?;

        // CVE-2011-0411 / RFC 3207 §4.2: any buffered plaintext bytes after `220 Ready\r\n`
        // indicate STARTTLS command injection or a desynchronized peer.
        if !reader.buffer().is_empty() {
            self.discard();
            return Err(Error::Protocol("Unexpected trailing plaintext bytes before STARTTLS upgrade".into()));
        }

        // Discard pre-TLS capabilities immediately before upgrading.
        self.capabilities = Capabilities::none();

        let Transport::Plain(tcp) = reader.into_inner() else {
            return Err(Error::Protocol("Already using TLS".into()));
        };
        let tls_stream = tls_handshake(tcp, peer_name, self.timeouts.connect).await?;
        self.stream = Some(BufReader::new(Transport::Tls(Box::new(tls_stream))));
        self.is_tls = true;
        self.hello(domain).await
    }

    async fn authenticate(&mut self, authenticators: &[Authenticator], encryption: Encryption) -> Result<()> {
        if authenticators.is_empty() {
            return Ok(());
        }

        // Prevent silent credential disclosure if a MITM stripped STARTTLS under Opportunistic.
        if !self.is_tls && encryption != Encryption::None {
            return Err(Error::Capability("Refusing to send AUTH credentials over an unencrypted connection".into()));
        }

        if !self.capabilities.has("AUTH") {
            return Err(Error::Capability("The server does not advertise AUTH".into()));
        }

        for auth in authenticators {
            match auth {
                Authenticator::Plain { username, password } if self.capabilities.supports_auth("PLAIN") => {
                    if username.bytes().any(|b| b == 0 || b == b'\r' || b == b'\n')
                        || password.bytes().any(|b| b == 0 || b == b'\r' || b == b'\n')
                    {
                        return Err(Error::Message("AUTH PLAIN credentials must not contain NUL, CR, or LF".into()));
                    }
                    let mut raw = Vec::with_capacity(username.len() + password.len() + 2);
                    raw.push(0);
                    raw.extend_from_slice(username.as_bytes());
                    raw.push(0);
                    raw.extend_from_slice(password.as_bytes());
                    let encoded = BASE64.encode(&raw);

                    // RFC 4954 §4: fall back to two-step AUTH PLAIN if initial line > 512 octets.
                    if "AUTH PLAIN ".len() + encoded.len() + 2 <= MAX_COMMAND_LINE_BYTES {
                        return self
                            .command(&format!("AUTH PLAIN {encoded}"), &[235])
                            .await
                            .map(|_| ())
                            .map_err(map_auth_error);
                    }
                    self.command("AUTH PLAIN", &[334]).await.map_err(map_auth_error)?;
                    return self.command(&encoded, &[235]).await.map(|_| ()).map_err(map_auth_error);
                }
                Authenticator::Login { username, password } if self.capabilities.supports_auth("LOGIN") => {
                    self.command("AUTH LOGIN", &[334]).await.map_err(map_auth_error)?;
                    self.command(&BASE64.encode(username.as_bytes()), &[334]).await.map_err(map_auth_error)?;
                    self.command(&BASE64.encode(password.as_bytes()), &[235]).await.map_err(map_auth_error)?;
                    return Ok(());
                }
                _ => {}
            }
        }

        Err(Error::Capability("The server does not offer any supported AUTH mechanism".into()))
    }

    async fn command(&mut self, command: &str, expected: &[u16]) -> Result<Reply> {
        if command.contains('\r') || command.contains('\n') {
            return Err(Error::Protocol("A command must not span lines".into()));
        }
        let line = format!("{command}\r\n");
        if let Err(err) = self.write_all(line.as_bytes()).await {
            self.discard();
            return Err(err);
        }
        self.expect(expected).await
    }

    async fn write_all(&mut self, data: &[u8]) -> Result<()> {
        let reader = self.stream.as_mut().ok_or_else(|| Error::Connection("Connection closed".into()))?;
        timeout(self.timeouts.write, reader.get_mut().write_all(data))
            .await
            .map_err(|_| Error::Timeout("SMTP write timed out".into()))?
            .map_err(|e| Error::Connection(format!("SMTP write failed: {e}")))?;
        timeout(self.timeouts.write, reader.get_mut().flush())
            .await
            .map_err(|_| Error::Timeout("SMTP flush timed out".into()))?
            .map_err(|e| Error::Connection(format!("SMTP flush failed: {e}")))?;
        Ok(())
    }

    async fn expect(&mut self, expected: &[u16]) -> Result<Reply> {
        let reply = match self.read_reply().await {
            Ok(reply) => reply,
            Err(err) => {
                self.discard();
                return Err(err);
            }
        };
        self.last_reply = Instant::now();
        if expected.contains(&reply.code) {
            return Ok(reply);
        }
        if reply.code == 421 {
            self.discard();
        }
        Err(Error::Transaction { message: reply.to_string(), reply, rejected: BTreeMap::new() })
    }

    async fn read_reply(&mut self) -> Result<Reply> {
        let deadline = TokioInstant::now() + self.timeouts.read;
        let reader = self.stream.as_mut().ok_or_else(|| Error::Connection("Connection closed".into()))?;
        let mut lines = Vec::new();
        let mut code: Option<u16> = None;

        for _ in 0..MAX_LINES {
            let mut raw = Vec::new();
            // Bound reads to MAX_LINE_BYTES + 1 so a hostile peer cannot OOM us with an endless line.
            let mut limited = reader.take((MAX_LINE_BYTES + 1) as u64);
            let n = timeout_at(deadline, limited.read_until(b'\n', &mut raw))
                .await
                .map_err(|_| Error::Timeout("SMTP read timed out".into()))?
                .map_err(|e| Error::Connection(format!("SMTP read failed: {e}")))?;
            if n == 0 {
                return Err(Error::Connection("SMTP server closed connection".into()));
            }
            if raw.len() > MAX_LINE_BYTES {
                return Err(Error::Protocol("SMTP reply line exceeded maximum length".into()));
            }
            if !raw.ends_with(b"\n") {
                return Err(Error::Protocol("SMTP server closed connection mid-line".into()));
            }

            while raw.last().is_some_and(|&b| b == b'\n' || b == b'\r') {
                raw.pop();
            }
            let line = String::from_utf8_lossy(&raw);
            if line.len() < 3 || !line.as_bytes()[..3].iter().all(u8::is_ascii_digit) {
                return Err(Error::Protocol(format!("Invalid SMTP reply: {line}")));
            }
            let parsed_code: u16 =
                line[..3].parse().map_err(|_| Error::Protocol(format!("Invalid SMTP reply code: {line}")))?;
            if let Some(prev) = code
                && prev != parsed_code
            {
                return Err(Error::Protocol(format!("Mismatched multiline SMTP code: {line}")));
            }
            code = Some(parsed_code);
            let sep = line.as_bytes().get(3).copied();
            let text = if line.len() > 4 { line[4..].to_owned() } else { String::new() };
            lines.push(text);
            match sep {
                Some(b'-') => continue,
                Some(b' ') | None => return Ok(Reply::new(parsed_code, lines)),
                Some(_) => {
                    return Err(Error::Protocol(format!("Malformed SMTP reply separator: {line}")));
                }
            }
        }
        Err(Error::Protocol("SMTP reply exceeded maximum line count".into()))
    }

    fn discard(&mut self) {
        self.stream = None;
        self.ready = false;
        self.transactions = 0;
        self.capabilities = Capabilities::none();
    }
}

fn validate_ehlo_domain(domain: &str) -> Result<()> {
    if domain.is_empty() || !domain.bytes().all(|b| (0x21..=0x7E).contains(&b)) {
        return Err(Error::Message(format!("Invalid EHLO domain: {domain:?}")));
    }
    Ok(())
}

/// Reject bare `\r` or bare `\n` per RFC 5321 §2.3.8 to prevent SMTP smuggling (CVE-2023-51764).
fn validate_crlf_only(content: &[u8]) -> Result<()> {
    let mut i = 0;
    while i < content.len() {
        match content[i] {
            b'\r' => {
                if i + 1 < content.len() && content[i + 1] == b'\n' {
                    i += 2;
                } else {
                    return Err(Error::Message("Raw SMTP content must not contain bare CR (RFC 5321 §2.3.8)".into()));
                }
            }
            b'\n' => {
                return Err(Error::Message("Raw SMTP content must not contain bare LF (RFC 5321 §2.3.8)".into()));
            }
            _ => i += 1,
        }
    }
    Ok(())
}

fn map_auth_error(err: Error) -> Error {
    match err {
        Error::Transaction { reply, message, .. } => {
            Error::Authentication { code: reply.code, message, permanent: reply.code >= 500 }
        }
        other => other,
    }
}

async fn tls_handshake(tcp: TcpStream, peer_name: &str, connect_timeout: Duration) -> Result<TlsStream<TcpStream>> {
    let connector = tls_connector();
    let server_name = ServerName::try_from(peer_name.to_owned())
        .map_err(|_| Error::Connection(format!("Invalid TLS peer name: {peer_name}")))?;
    timeout(connect_timeout, connector.connect(server_name, tcp))
        .await
        .map_err(|_| Error::Timeout(format!("TLS handshake with {peer_name} timed out")))?
        .map_err(|e| Error::Connection(format!("TLS handshake with {peer_name} failed: {e}")))
}

fn tls_connector() -> TlsConnector {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        Arc::new(
            rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("aws-lc-rs supports TLS 1.2 and 1.3")
                .with_root_certificates(roots)
                .with_no_client_auth(),
        )
    });
    TlsConnector::from(Arc::clone(config))
}

/// RFC 5321 §4.5.2 dot-stuffing for CRLF-only wire content, ending with `.\r\n`.
fn dot_stuff(content: &[u8]) -> Vec<u8> {
    if content.is_empty() {
        return b".\r\n".to_vec();
    }
    let mut out = Vec::with_capacity(content.len() + 16);
    let mut at_line_start = true;
    let mut i = 0;
    while i < content.len() {
        let b = content[i];
        if at_line_start && b == b'.' {
            out.push(b'.');
        }
        out.push(b);
        if b == b'\r' && i + 1 < content.len() && content[i + 1] == b'\n' {
            out.push(b'\n');
            at_line_start = true;
            i += 2;
        } else {
            at_line_start = false;
            i += 1;
        }
    }
    if !out.ends_with(b"\r\n") {
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b".\r\n");
    out
}

fn extract_queue_id(reply: &Reply) -> Option<String> {
    let first = reply.lines.first()?;
    let mut tokens = first.split_ascii_whitespace();
    while let Some(tok) = tokens.next() {
        if (tok.eq_ignore_ascii_case("as") || tok.eq_ignore_ascii_case("id"))
            && let Some(id) = tokens.next()
        {
            return Some(id.trim_matches(|c| matches!(c, '<' | '>' | ',')).to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;
    use crate::address::Address;

    #[test]
    fn dot_stuffs_crlf_lines_and_rejects_bare_cr_or_lf() {
        assert_eq!(dot_stuff(b""), b".\r\n");
        let stuffed = dot_stuff(b"Hello\r\n.leading\r\n..\r\nend");
        assert_eq!(stuffed, b"Hello\r\n..leading\r\n...\r\nend\r\n.\r\n");
        assert!(validate_crlf_only(b"ok\r\nline\r\n").is_ok());
        assert!(validate_crlf_only(b"smuggle\r.\r\n").is_err());
        assert!(validate_crlf_only(b"smuggle\n.\n").is_err());
    }

    #[test]
    fn redacts_authenticator_passwords_in_debug() {
        let plain = Authenticator::Plain { username: "alice".into(), password: "super-secret-password".into() };
        let login = Authenticator::Login { username: "bob".into(), password: "another-secret-password".into() };
        let p_dbg = format!("{plain:?}");
        let l_dbg = format!("{login:?}");
        assert!(!p_dbg.contains("super-secret-password"));
        assert!(!l_dbg.contains("another-secret-password"));
        assert!(p_dbg.contains("<redacted>"));
    }

    #[test]
    fn tls_connector_offers_x25519mlkem768_first() {
        let connector = tls_connector();
        let groups = &connector.config().crypto_provider().kx_groups;
        assert_eq!(groups.first().map(|group| group.name()), Some(rustls::NamedGroup::X25519MLKEM768));
    }

    #[tokio::test]
    async fn negotiates_ehlo_auth_plain_size_and_partial_recipient_refusal() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();

            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            let mut saw_size = false;
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250-mock.local\r\n250-SIZE 1048576\r\n250 AUTH PLAIN LOGIN\r\n").await.unwrap();
                } else if line.starts_with("AUTH PLAIN ") {
                    write.write_all(b"235 Authenticated\r\n").await.unwrap();
                } else if line.starts_with("MAIL FROM:") {
                    saw_size = line.contains(" SIZE=");
                    write.write_all(b"250 OK\r\n").await.unwrap();
                } else if line == "RCPT TO:<bad@example.test>" {
                    write.write_all(b"550 5.1.1 User unknown\r\n").await.unwrap();
                } else if line.starts_with("RCPT TO:") {
                    write.write_all(b"250 OK\r\n").await.unwrap();
                } else if line == "DATA" {
                    write.write_all(b"354 Go ahead\r\n").await.unwrap();
                    while let Ok(Some(body_line)) = lines.next_line().await {
                        if body_line == "." {
                            break;
                        }
                    }
                    write.write_all(b"250 2.0.0 OK queued as Q12345\r\n").await.unwrap();
                } else if line == "QUIT" {
                    write.write_all(b"221 Bye\r\n").await.unwrap();
                    break;
                }
            }
            saw_size
        });

        let mut client = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port },
            "client.local",
            &[Authenticator::Plain { username: "u".into(), password: "p".into() }],
            Encryption::None,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap();

        let msg = Message::builder(Address::new("sender@example.test", "Sender").unwrap())
            .to(Address::bare("good@example.test").unwrap())
            .to(Address::bare("bad@example.test").unwrap())
            .subject("Hi")
            .text("Hello")
            .build()
            .unwrap();

        let result = client.send(&msg).await.unwrap();
        assert_eq!(result.message_id.as_deref(), Some("Q12345"));
        assert_eq!(result.accepted, vec!["good@example.test"]);
        assert!(result.rejected.contains_key("bad@example.test"));
        client.close().await;
        assert!(server.await.unwrap());
    }

    #[tokio::test]
    async fn blocks_starttls_trailing_byte_injection() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250-mock.local\r\n250 STARTTLS\r\n").await.unwrap();
                } else if line == "STARTTLS" {
                    // Simulate CVE-2011-0411 MITM injecting extra plaintext after 220 Ready.
                    write.write_all(b"220 Ready\r\n250 INJECTED\r\n").await.unwrap();
                    break;
                }
            }
        });

        let err = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port },
            "client.local",
            &[],
            Encryption::StartTls,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, Error::Protocol(msg) if msg.contains("trailing plaintext")));
    }

    #[tokio::test]
    async fn refuses_cleartext_auth_under_opportunistic_downgrade() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    // STARTTLS stripped by MITM; AUTH still advertised.
                    write.write_all(b"250-mock.local\r\n250 AUTH PLAIN\r\n").await.unwrap();
                    break;
                }
            }
        });

        let err = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port },
            "client.local",
            &[Authenticator::Plain { username: "u".into(), password: "secret".into() }],
            Encryption::Opportunistic,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, Error::Capability(msg) if msg.contains("unencrypted")));
    }

    #[tokio::test]
    async fn resets_session_on_data_failure_and_reports_unconfirmed_after_dot() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            let mut data_count = 0usize;
            let mut saw_rset = false;
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250 mock.local\r\n").await.unwrap();
                } else if line.starts_with("MAIL FROM:") || line.starts_with("RCPT TO:") {
                    write.write_all(b"250 OK\r\n").await.unwrap();
                } else if line == "RSET" {
                    saw_rset = true;
                    write.write_all(b"250 Reset OK\r\n").await.unwrap();
                } else if line == "DATA" {
                    data_count += 1;
                    if data_count == 1 {
                        write.write_all(b"451 Try later\r\n").await.unwrap();
                    } else {
                        write.write_all(b"354 Go ahead\r\n").await.unwrap();
                        while let Ok(Some(body_line)) = lines.next_line().await {
                            if body_line == "." {
                                break;
                            }
                        }
                        // Drop right after terminating dot -> Unconfirmed.
                        break;
                    }
                }
            }
            saw_rset
        });

        let mut client = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port },
            "client.local",
            &[],
            Encryption::None,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap();

        let msg = Message::builder(Address::bare("a@example.test").unwrap())
            .to(Address::bare("b@example.test").unwrap())
            .text("Hi")
            .build()
            .unwrap();

        // First DATA fails with 451 -> client issues RSET and remains ready.
        let err1 = client.send(&msg).await.unwrap_err();
        assert_eq!(err1.code(), 451);
        assert!(err1.is_retryable());
        assert!(client.is_ready());

        // Second DATA drops after dot -> Unconfirmed (NOT retryable).
        let err2 = client.send(&msg).await.unwrap_err();
        assert!(err2.is_unconfirmed());
        assert!(!err2.is_retryable());
        assert!(server.await.unwrap());
    }

    #[tokio::test]
    async fn bounds_oversized_reply_line_and_supports_helo_fallback_and_auth_login() {
        // 1. Oversized reply line (no newline) rejected cleanly without OOM.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let giant = vec![b'A'; MAX_LINE_BYTES + 256];
            let _ = sock.write_all(&giant).await;
        });
        let err = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port },
            "client.local",
            &[],
            Encryption::None,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, Error::Protocol(msg) if msg.contains("maximum length")));

        // 2. EHLO 500 -> HELO fallback.
        let listener2 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port2 = listener2.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (sock, _) = listener2.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 old.local SMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"500 Unknown command\r\n").await.unwrap();
                } else if line.starts_with("HELO ") {
                    write.write_all(b"250 old.local\r\n").await.unwrap();
                } else if line == "QUIT" {
                    write.write_all(b"221 Bye\r\n").await.unwrap();
                    break;
                }
            }
        });
        let mut client2 = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port: port2 },
            "client.local",
            &[],
            Encryption::None,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap();
        assert!(client2.is_ready());
        client2.close().await;

        // 3. AUTH LOGIN + two-step AUTH PLAIN (>512 bytes).
        let listener3 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port3 = listener3.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (sock, _) = listener3.accept().await.unwrap();
            let (read, mut write) = sock.into_split();
            let mut lines = BufReader::new(read).lines();
            write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.starts_with("EHLO ") {
                    write.write_all(b"250-mock.local\r\n250 AUTH PLAIN LOGIN\r\n").await.unwrap();
                } else if line == "AUTH PLAIN" {
                    write.write_all(b"334 \r\n").await.unwrap();
                    let _ = lines.next_line().await;
                    write.write_all(b"235 OK\r\n").await.unwrap();
                } else if line == "QUIT" {
                    write.write_all(b"221 Bye\r\n").await.unwrap();
                    break;
                }
            }
        });
        let mut client3 = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port: port3 },
            "client.local",
            &[Authenticator::Plain { username: "u".into(), password: "x".repeat(450) }],
            Encryption::None,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap();
        assert!(client3.is_ready());
        client3.close().await;
    }

    #[tokio::test]
    async fn treats_failed_data_write_as_unconfirmed_not_stale_pre_dot() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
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
                    // Close socket immediately so writing the large DATA payload fails in write_all.
                    break;
                }
            }
        });

        let mut client = Client::connect(
            &Target::Host { host: "127.0.0.1".into(), port },
            "client.local",
            &[],
            Encryption::None,
            Timeouts::default(),
            &Tls::default(),
        )
        .await
        .unwrap();

        let big_body = "A".repeat(2 * 1024 * 1024);
        let msg = Message::builder(Address::bare("a@example.test").unwrap())
            .to(Address::bare("b@example.test").unwrap())
            .text(big_body)
            .build()
            .unwrap();

        let err = client.send(&msg).await.unwrap_err();
        assert!(err.is_unconfirmed(), "expected Unconfirmed, got {err:?}");
        assert!(!err.is_stale_pre_dot());
        assert!(!err.is_retryable());
    }
}
