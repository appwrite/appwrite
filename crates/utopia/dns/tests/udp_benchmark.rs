//! Run with `cargo test --release -p utopia-dns --test udp_benchmark -- --ignored --nocapture`.
//! Copy this file to the base revision to compare the unchanged caller on the same host.

use std::time::{Duration, Instant};

use utopia_async::net::UdpSocket;
use utopia_dns::Client;
use utopia_dns::message::{Message, Question, Record};

#[utopia_async::test]
#[ignore = "loopback benchmark"]
async fn first_answer() {
    const WARMUP: usize = 500;
    const QUERIES: usize = 10_000;
    let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();
    let query = Message::query(Question::new("example.test", Record::TYPE_A), Some(42), true);
    let response = Message::response(query.header(), 0).build().unwrap().encode(None).unwrap();
    let serve = utopia_async::spawn(async move {
        let mut buffer = [0; 512];
        for _ in 0..WARMUP + QUERIES {
            let (_, peer) = server.recv_from(&mut buffer).await.unwrap();
            server.send_to(&response, peer).await.unwrap();
        }
    });
    let client = Client::new("127.0.0.1", port, Duration::from_secs(3), false).unwrap();
    for _ in 0..WARMUP {
        client.query(&query).await.unwrap();
    }
    let start = Instant::now();
    for _ in 0..QUERIES {
        client.query(&query).await.unwrap();
    }
    let elapsed = start.elapsed();
    serve.await.unwrap();
    println!("ns/query {}", elapsed.as_nanos() / QUERIES as u128);
}
