use std::net::Ipv4Addr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result, ok, params, route, shadow};
use serde::Serialize;
use tokio::net::UdpSocket;
use tokio::time::timeout;
use utopia_http::Method;

params! { Params {} }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthTime {
    remote_time: i64,
    local_time: i64,
    diff: i64,
}

#[derive(Clone, Copy)]
struct ShadowTimeProbe;

impl Reason for ShadowTimeProbe {
    fn name(self) -> &'static str {
        "health-time-shadow"
    }

    fn message(self) -> &'static str {
        "Shadow requests cannot contact the time server."
    }
}

pub(crate) const ROUTE: Route = route!(
    Method::GET, "/v1/health/time", namespace: "", name: "getTime", sdk: "",
    scopes: &["health.read"], groups: &[Group::Api, Group::Health], labels: Labels::NONE,
    summary: "Get time",
    description: "",
    group: "",
    auth: &[],
    params: Params, responses: &[ok!("healthTime")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    if ctx.is_shadow() || shadow::dry_run().is_some() {
        return Err(ctx.refuse(ShadowTimeProbe));
    }

    let remote_time = timeout(Duration::from_secs(5), remote_seconds())
        .await
        .map_err(|_| failure("Time server request timed out"))??;
    let local_time =
        SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| failure("Invalid local time"))?.as_secs() as i64;
    let diff = remote_time - local_time;
    if diff.abs() > 60 {
        return Err(failure("Server time gaps detected"));
    }

    Ok(ctx.ok(&HealthTime { remote_time, local_time, diff }))
}

fn failure(message: &'static str) -> Error {
    Error::with_message(ErrorType::GeneralServerError, message)
}

async fn remote_seconds() -> Result<i64> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.map_err(|_| failure("Failed to create socket"))?;
    socket.connect(("time.google.com", 123)).await.map_err(|_| failure("Failed to connect to time server"))?;

    let mut packet = [0_u8; 48];
    packet[0] = 0x23; // NTP version 4, client mode.
    socket.send(&packet).await.map_err(|_| failure("Failed to send NTP request"))?;
    let size = socket.recv(&mut packet).await.map_err(|_| failure("Failed to receive NTP response"))?;
    if size == 0 {
        return Err(failure("Failed to receive NTP response"));
    }
    if size != packet.len() {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("Invalid NTP response: received {size} bytes instead of 48"),
        ));
    }

    // PHP reads word nine, the seconds of the server's receive timestamp.
    let seconds = u32::from_be_bytes([packet[32], packet[33], packet[34], packet[35]]);
    Ok(i64::from(seconds) - 2_208_988_800)
}
