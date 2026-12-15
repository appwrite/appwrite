//! Only a missing UDP answer gets a second attempt, and only on request.

use std::time::Duration;

use utopia_async::net::UdpSocket;
use utopia_dns::Client;
use utopia_dns::message::{Message, Question, RCODE_NOERROR, RCODE_NXDOMAIN, Record};
use utopia_dns::validator::Dns;

fn query() -> Message {
    Message::query(Question::new("example.test", Record::TYPE_A), None, true)
}

#[utopia_async::test]
async fn unanswered_queries_stop_at_the_configured_attempt() {
    for attempts in [1, 2] {
        let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let client =
            Client::new("127.0.0.1", server.local_addr().unwrap().port(), Duration::from_millis(30), false).unwrap();
        let client = if attempts == 2 { client.with_udp_retry(true) } else { client };
        let request = query();
        let err = client.query(&request).await.unwrap_err();
        assert!(err.to_string().contains("Failed to receive data"), "{err}");
        let mut buffer = [0; 512];
        for _ in 0..attempts {
            let (n, _) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(buffer[..n], request.encode(None).unwrap()[..]);
        }
        assert_eq!(server.recv_from(&mut buffer).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }
}

#[utopia_async::test]
async fn a_negative_answer_on_either_attempt_is_final() {
    for drop_first in [false, true] {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        let serve = async {
            let mut buffer = [0; 512];
            let (n, peer) = server.recv_from(&mut buffer).await.unwrap();
            let request = Message::decode(&buffer[..n]).unwrap();
            if drop_first {
                let mut second = [0; 512];
                assert_eq!(server.recv_from(&mut second).await.unwrap(), (n, peer));
                assert_eq!(second[..n], buffer[..n]);
            }
            let answer = Message::response(request.header(), RCODE_NXDOMAIN).build().unwrap().encode(None).unwrap();
            server.send_to(&answer, peer).await.unwrap();
        };
        let client = Client::new("127.0.0.1", port, Duration::from_millis(200), false).unwrap().with_udp_retry(true);
        let request = query();
        let exchange = async { utopia_async::join!(serve, client.query(&request)) };
        let (_, answer) = utopia_async::timeout(Duration::from_secs(2), exchange).await.unwrap();
        assert_eq!(answer.unwrap().header().response_code, RCODE_NXDOMAIN);
    }
}

#[utopia_async::test]
async fn validator_accepts_a_match_on_the_second_attempt() {
    let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let validator = Dns::new("192.0.2.1", Record::TYPE_A, "127.0.0.1")
        .with_port(server.local_addr().unwrap().port())
        .with_udp_retry(true);
    let serve = async {
        let mut buffer = [0; 512];
        server.recv_from(&mut buffer).await.unwrap(); // Drop the first query.
        let (n, peer) = server.recv_from(&mut buffer).await.unwrap();
        let request = Message::decode(&buffer[..n]).unwrap();
        let answer = Message::response(request.header(), RCODE_NOERROR)
            .answers(vec![Record::new("example.test", Record::TYPE_A).with_rdata("192.0.2.1")])
            .build()
            .unwrap();
        server.send_to(&answer.encode(None).unwrap(), peer).await.unwrap();
    };
    let exchange = async { utopia_async::join!(serve, validator.check(Some("example.test"))) };
    let (_, check) = utopia_async::timeout(Duration::from_secs(8), exchange).await.unwrap();
    assert!(check.unwrap().valid);
}
