//! The container healthcheck (`appwrite-rust health`): a blocking `GET /v1/health/version`
//! against the local server, for images with no curl.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// How long the probe waits for the status line, from the connection on.
const TIMEOUT: Duration = Duration::from_secs(3);

/// The longest status line the probe reads before it gives up on one.
const LINE_MAX: usize = 1024;

/// 0 when the server on `_APP_RUST_PORT` answers `GET /v1/health/version` with a 200, else 1.
pub fn probe() -> i32 {
    let port = appwrite_core::config::env_int("_APP_RUST_PORT", 8080) as u16;
    if healthy(port, TIMEOUT) { 0 } else { 1 }
}

/// Whether `127.0.0.1:port` answers `GET /v1/health/version` with a 200 status line within
/// `timeout`. The status line may arrive in any number of reads.
fn healthy(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    let Ok(mut stream) = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), timeout) else {
        return false;
    };
    let request = "GET /v1/health/version HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut head = Vec::with_capacity(64);
    let mut buffer = [0u8; 64];
    let end = loop {
        if let Some(end) = head.windows(2).position(|pair| pair == b"\r\n") {
            break end;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if head.len() >= LINE_MAX || left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            return false;
        }
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return false,
            Ok(n) => head.extend_from_slice(&buffer[..n]),
        }
    };
    // `HTTP/1.1 200 OK`: the code is the second field of the status line.
    let line = &head[..end];
    let mut fields = line.split(|&b| b == b' ');
    matches!((fields.next(), fields.next()), (Some(version), Some(b"200")) if version.starts_with(b"HTTP/"))
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    /// A server on a free port that reads the request, then writes `response` in pieces of
    /// `piece` bytes, pausing `pause` before each.
    fn server(response: &'static [u8], piece: usize, pause: Duration) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_nodelay(true).unwrap();
            let mut request = [0u8; 256];
            let _ = stream.read(&mut request);
            for chunk in response.chunks(piece) {
                thread::sleep(pause);
                if stream.write_all(chunk).and_then(|()| stream.flush()).is_err() {
                    return;
                }
            }
        });
        port
    }

    #[test]
    fn status_line_one_byte_at_a_time_is_healthy() {
        let port = server(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}", 1, Duration::from_millis(5));
        assert!(healthy(port, TIMEOUT));
    }

    #[test]
    fn status_503_is_unhealthy() {
        let port = server(b"HTTP/1.1 503 Service Unavailable\r\ncontent-length: 0\r\n\r\n", usize::MAX, Duration::ZERO);
        assert!(!healthy(port, TIMEOUT));
    }

    #[test]
    fn status_line_cut_short_is_unhealthy() {
        let port = server(b"HTTP/1.1 200", usize::MAX, Duration::ZERO);
        assert!(!healthy(port, TIMEOUT));
    }

    #[test]
    fn connection_refused_is_unhealthy() {
        // Bound but not listening, so that no other process gets the port.
        let reserved = tokio::net::TcpSocket::new_v4().unwrap();
        reserved.bind(([127, 0, 0, 1], 0).into()).unwrap();
        let port = reserved.local_addr().unwrap().port();
        assert!(!healthy(port, TIMEOUT));
    }

    #[test]
    fn status_line_slower_than_timeout_is_unhealthy() {
        let port = server(b"HTTP/1.1 200 OK\r\n\r\n", 9, Duration::from_millis(400));
        assert!(!healthy(port, Duration::from_millis(200)));
    }
}
