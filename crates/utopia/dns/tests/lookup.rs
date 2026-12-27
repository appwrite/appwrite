//! What `Recursive` asks its servers.

use std::time::Duration;

use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
use utopia_async::net::{TcpListener, TcpStream};
use utopia_dns::lookup::{Lookup, Recursive};
use utopia_dns::message::{Message, RCODE_NOERROR, Record};

async fn question(server: &TcpListener) -> (TcpStream, Message) {
    let (mut stream, _) = server.accept().await.unwrap();
    let mut query = vec![0; stream.read_u16().await.unwrap().into()];
    stream.read_exact(&mut query).await.unwrap();
    (stream, Message::decode(&query).unwrap())
}

/// The server answers neither family before it has been asked for both.
#[utopia_async::test]
async fn both_families_are_asked_for_at_once() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let serve = async {
        for (mut stream, query) in [question(&server).await, question(&server).await] {
            let asked = query.questions()[0].clone();
            let address = if asked.ty == Record::TYPE_A { "93.184.216.34" } else { "2606:4700::1111" };
            let record = Record::new("example.test", asked.ty).with_ttl(60).with_rdata(address);
            let answer = Message::response(query.header(), RCODE_NOERROR).questions(vec![asked]).answers(vec![record]);
            let answer = answer.build().unwrap().encode(None).unwrap();
            stream.write_u16(answer.len() as u16).await.unwrap();
            stream.write_all(&answer).await.unwrap();
        }
    };
    let lookup = Recursive::new(&[server.local_addr().unwrap().to_string()]).unwrap();
    let exchange = async { utopia_async::join!(serve, lookup.addresses("example.test")).1 };
    let addresses = utopia_async::timeout(Duration::from_secs(2), exchange).await.unwrap();
    assert_eq!(addresses, ["93.184.216.34", "2606:4700::1111"]);
}
