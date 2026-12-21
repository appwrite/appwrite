use std::io;
use std::time::Duration;

use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result, ok, params, route, shadow};
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;
use utopia_http::Method;

params! { Params {} }

#[derive(Serialize)]
struct HealthAntivirus {
    version: String,
    status: &'static str,
}

#[derive(Clone, Copy)]
struct ShadowAntivirusProbe;

impl Reason for ShadowAntivirusProbe {
    fn name(self) -> &'static str {
        "health-antivirus-shadow"
    }

    fn message(self) -> &'static str {
        "Shadow requests cannot contact the antivirus server."
    }
}

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/anti-virus", namespace: "", name: "getAntivirus", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get antivirus",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthAntivirus")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    if utopia_system::env("_APP_STORAGE_ANTIVIRUS").as_deref() == Some("disabled") {
        return Ok(ctx.ok(&HealthAntivirus { version: String::new(), status: "disabled" }));
    }
    if ctx.is_shadow() || shadow::dry_run().is_some() {
        return Err(ctx.refuse(ShadowAntivirusProbe));
    }

    let host = utopia_system::env_or("_APP_STORAGE_ANTIVIRUS_HOST", "clamav");
    let port = utopia_system::env_or("_APP_STORAGE_ANTIVIRUS_PORT", "3310").parse().map_err(|_| unavailable())?;
    let result = timeout(Duration::from_secs(5), probe(&host, port))
        .await
        .map_err(|_| unavailable())?
        .map_err(|_| unavailable())?;
    Ok(ctx.ok(&result))
}

fn unavailable() -> Error {
    Error::with_message(ErrorType::GeneralServerError, "Antivirus is not available")
}

async fn probe(host: &str, port: u16) -> io::Result<HealthAntivirus> {
    let version = command(host, port, b"VERSION").await?;
    let status = if command(host, port, b"PING").await? == "PONG" { "pass" } else { "fail" };
    Ok(HealthAntivirus { version, status })
}

// Like Appwrite's PHP ClamAV client, use a fresh connection per command.
async fn command(host: &str, port: u16, command: &[u8]) -> io::Result<String> {
    let mut socket = TcpStream::connect((host, port)).await?;
    socket.write_all(command).await?;
    let mut reply = Vec::new();
    BufReader::new(socket.take(20_000)).read_until(b'\n', &mut reply).await?;
    let text = std::str::from_utf8(&reply).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(text.trim_matches([' ', '\t', '\r', '\n', '\0', '\x0b']).to_owned())
}
