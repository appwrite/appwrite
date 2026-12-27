//! ClamAV `zINSTREAM` TCP antivirus scanner for local file uploads.

use utopia_async::io::{AsyncReadExt, AsyncWriteExt};

pub(crate) enum ScanOutcome {
    Clean,
    Infected,
    Failed(String),
}

pub(crate) async fn scan(host: &str, port: u16, data: &[u8]) -> ScanOutcome {
    let mut stream = match utopia_async::net::TcpStream::connect((host, port)).await {
        Ok(s) => s,
        Err(e) => return ScanOutcome::Failed(format!("Unable to connect to ClamAV server: {e}")),
    };
    if let Err(e) = stream.write_all(b"zINSTREAM\0").await {
        return ScanOutcome::Failed(e.to_string());
    }
    for chunk in data.chunks(8192) {
        let len = (chunk.len() as u32).to_be_bytes();
        if let Err(e) = stream.write_all(&len).await {
            return ScanOutcome::Failed(e.to_string());
        }
        if let Err(e) = stream.write_all(chunk).await {
            return ScanOutcome::Failed(e.to_string());
        }
    }
    if let Err(e) = stream.write_all(&0u32.to_be_bytes()).await {
        return ScanOutcome::Failed(e.to_string());
    }
    const CLAMAV_MAX: usize = 20_000;
    let mut reply = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = match stream.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return ScanOutcome::Failed(e.to_string()),
        };
        let chunk = &buf[..n];
        if let Some(pos) = chunk.iter().position(|&b| b == 0 || b == b'\n') {
            reply.extend_from_slice(&chunk[..pos]);
            break;
        }
        reply.extend_from_slice(chunk);
        if reply.len() >= CLAMAV_MAX {
            reply.truncate(CLAMAV_MAX);
            break;
        }
    }
    let text = String::from_utf8_lossy(&reply);
    let trimmed = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let status = trimmed.rsplit(':').next().unwrap_or(trimmed).trim();
    if status == "OK" {
        ScanOutcome::Clean
    } else if status.ends_with("FOUND") {
        ScanOutcome::Infected
    } else {
        ScanOutcome::Failed(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    async fn mock_clamd(reply: &'static [u8]) -> (u16, utopia_async::JoinHandle<()>) {
        let listener = utopia_async::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = utopia_async::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            // Consume zINSTREAM\0 + framed chunks until 0-length terminator.
            let mut cmd = [0u8; 10];
            sock.read_exact(&mut cmd).await.unwrap();
            assert_eq!(&cmd, b"zINSTREAM\0");
            loop {
                let mut len = [0u8; 4];
                sock.read_exact(&mut len).await.unwrap();
                let n = u32::from_be_bytes(len) as usize;
                if n == 0 {
                    break;
                }
                let mut payload = vec![0u8; n];
                sock.read_exact(&mut payload).await.unwrap();
            }
            sock.write_all(reply).await.unwrap();
            // Keep the connection open to prove scan() does not wait for EOF.
            utopia_async::sleep(Duration::from_secs(30)).await;
        });
        (port, handle)
    }

    #[utopia_async::test]
    async fn reads_nul_terminated_reply_without_waiting_for_eof() {
        let (clean_port, clean_task) = mock_clamd(b"stream: OK\0").await;
        let outcome = utopia_async::timeout(Duration::from_secs(2), scan("127.0.0.1", clean_port, b"safe"))
            .await
            .expect("scan must not wait for EOF");
        assert!(matches!(outcome, ScanOutcome::Clean));
        clean_task.abort();

        let (bad_port, bad_task) = mock_clamd(b"stream: Eicar-Signature FOUND\0").await;
        let outcome = utopia_async::timeout(Duration::from_secs(2), scan("127.0.0.1", bad_port, b"eicar"))
            .await
            .expect("scan must not wait for EOF");
        assert!(matches!(outcome, ScanOutcome::Infected));
        bad_task.abort();
    }
}
