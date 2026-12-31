//! The connection a licence service is asked over, as this process opens it.
//!
//! No stand-in client is installed here: the requests leave through the client the API serves
//! devices with, to a service on this machine.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use appwrite_core::platform::DefaultHooks;
use appwrite_videos::drm::provider;
use serde_json::json;
use utopia_database::{Document, Value};
use utopia_video::{Key, Protection, Scheme, System};

/// One request as `connection` carries it: its head, and the body its head announces.
fn carried_by(connection: &mut TcpStream) -> Vec<u8> {
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let read = connection.read(&mut buffer).unwrap();
        assert_ne!(read, 0, "the connection ended before a whole request");
        request.extend_from_slice(&buffer[..read]);
        let Some(head) = request.windows(4).position(|window| window == b"\r\n\r\n") else { continue };
        let lines = String::from_utf8_lossy(&request[..head]).to_ascii_lowercase();
        let length = lines.lines().find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok());
        if request.len() >= head + 4 + length.unwrap_or(0usize) {
            return request;
        }
    }
}

#[utopia_async::test]
async fn a_licence_request_that_crosses_a_closing_connection_is_asked_again() {
    // A project's licence service is never on loopback; this test's is.
    // SAFETY: this is the only test of its process, and nothing reads the environment before
    // the process client is made further down.
    unsafe { std::env::set_var("_APP_ALLOWED_INTERNAL_ADDRESSES", "127.0.0.1/32") };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/AcquireLicense", listener.local_addr().unwrap());
    // The service answers once, then ends the connection as the next request arrives on it:
    // what its idle timer does to a request that was already on its way.
    let service = std::thread::spawn(move || {
        let (mut idle, _) = listener.accept().unwrap();
        carried_by(&mut idle);
        idle.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nfirst").unwrap();
        let crossed = carried_by(&mut idle);
        drop(idle);
        let (mut fresh, _) = listener.accept().unwrap();
        let again = carried_by(&mut fresh);
        fresh.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nsecond").unwrap();
        (crossed, again)
    });
    let stored = json!({
        "provider": "axinom",
        "enabled": true,
        "credentials": { "communicationKey": "RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=" },
        "options": { "communicationKeyId": "aa0151d7-081c-4699-a049-fc584556c9d2", "widevineEndpoint": endpoint },
    });
    let mut row = Document::default();
    for (key, value) in stored.as_object().unwrap() {
        row.put(key.clone(), Value::from_json(value));
    }
    let key = Key::new("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff", None).unwrap();
    let cenc = Protection::new(Scheme::Cenc, key).unwrap();
    let axinom = provider(&DefaultHooks, false, &row).unwrap();

    assert_eq!(axinom.license(System::Widevine, b"one", &cenc, None).await.unwrap(), b"first");
    let licence = axinom.license(System::Widevine, b"two", &cenc, None).await;

    assert_eq!(licence.unwrap(), b"second");
    let (crossed, again) = service.join().unwrap();
    assert!(crossed.ends_with(b"two"), "{}", String::from_utf8_lossy(&crossed));
    assert_eq!(again, crossed, "the device's request is asked again as it was");
}
