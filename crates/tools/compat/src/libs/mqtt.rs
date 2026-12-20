//! Shared wire fixtures with tests/compat/mqtt/Adapter.php.
use crate::{adapter::Fault, bench::Bench};
use std::{
    hint::black_box,
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};
use utopia_mqtt::{
    Packet, Properties, Publish, Store,
    Version::{V3, V5},
    frame,
};

pub const BENCHES: &[(&str, &str)] = &[
    ("build3", "Encode a 3.1.1 QoS 1 publish"),
    ("build5", "Encode a 5.0 QoS 1 publish"),
    ("batch", "Encode 50 subscription filters"),
    ("connect", "Decode CONNECT with binary and repeated properties"),
    ("publish", "Decode a binary QoS 1 publish"),
    ("ack", "Decode a successful PUBACK"),
    ("mixed", "Decode SUBACK with a grant and a refusal"),
    ("refused", "Decode a refused PUBACK"),
    ("frames", "Split 50 complete frames and an incomplete tail"),
    ("fanout", "Match overlapping filters for 50 subscribers"),
    ("loopback", "Publish and read PUBACK over a reused local TCP connection"),
];

pub fn bench(name: &str) -> Result<Bench, Fault> {
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../tests/compat/mqtt/fixtures.json")).unwrap();
    let wire = |key: &str| hex::decode(fixtures[key].as_str().unwrap()).unwrap();
    let publish = Packet::Publish(Publish {
        topic: "a/b",
        payload: b"\0hi",
        qos: 1,
        id: 9,
        dup: true,
        retain: false,
        properties: Properties::default(),
    });
    let v = if name == "build3" { V3 } else { V5 };
    let msg = wire(if v == V3 { "publish3" } else { "publish5" });
    assert_eq!(publish.encode(v).unwrap(), msg);
    Ok(match name {
        "build3" | "build5" => Bench::sync(move || {
            black_box(publish.encode(v).unwrap());
        }),
        "batch" => {
            let names: Vec<_> = (0..50).map(|i| format!("a/{i}")).collect();
            let build = move || {
                Packet::Subscribe(7, names.iter().map(|s| (s.as_str(), 1)).collect(), Properties::default())
                    .encode(V5)
                    .unwrap()
            };
            assert_eq!(build(), wire("batch"));
            Bench::sync(move || {
                black_box(build());
            })
        }
        "connect" | "publish" | "ack" | "mixed" | "refused" => {
            let bytes = wire(match name {
                "connect" => "connect5",
                "publish" => "publish5",
                "ack" => "puback5",
                "mixed" => "suback5",
                _ => "refused",
            });
            let decoded = Packet::decode(&bytes, V5).unwrap();
            assert_eq!(decoded.encode(V5).unwrap(), bytes);
            match decoded {
                Packet::Connect(c) => assert_eq!(c.properties.user()["k"], "b"),
                Packet::Publish(p) => assert_eq!((p.topic, p.payload, p.id), ("a/b", b"\0hi".as_slice(), 9)),
                Packet::Puback(9, reason) => assert_eq!(reason, if name == "ack" { 0 } else { 135 }),
                Packet::Suback(7, codes, _) => assert_eq!(codes, [1, 135]),
                _ => panic!("unexpected MQTT fixture"),
            }
            Bench::sync(move || {
                black_box(Packet::decode(&bytes, V5).unwrap());
            })
        }
        "frames" => {
            let mut input = msg.repeat(50);
            input.extend(&msg[..3]);
            fn split(mut tail: &[u8]) -> (Vec<&[u8]>, &[u8]) {
                let mut packets = Vec::new();
                while let Some((packet, rest)) = frame(tail, 64000).unwrap() {
                    packets.push(packet);
                    tail = rest;
                }
                (packets, tail)
            }
            assert_eq!(split(&input), (vec![msg.as_slice(); 50], &msg[..3]));
            Bench::sync(move || {
                black_box(split(&input));
            })
        }
        "fanout" => {
            let mut store = Store::default();
            for fd in 1..=50 {
                store.subscribe("p", "u", "a/+", fd, 0).unwrap();
                store.subscribe("p", "u", "a/#", fd, 1).unwrap();
            }
            let lookup = move || store.subscribers("p", "a/b");
            assert_eq!(lookup(), (1..=50).map(|i| (i, 1)).collect());
            Bench::sync(move || {
                black_box(lookup());
            })
        }
        "loopback" => {
            let mut socket =
                TcpStream::connect("127.0.0.1:18997").map_err(|_| Fault::new("start tests/compat/mqtt/server.py"))?;
            socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut send = move || {
                socket.write_all(&publish.encode(V5).unwrap()).unwrap();
                let mut reply = [0; 4];
                socket.read_exact(&mut reply).unwrap();
                let Packet::Puback(id, reason) = Packet::decode(&reply, V5).unwrap() else { panic!("expected PUBACK") };
                (id, reason)
            };
            assert_eq!(send(), (9, 0));
            Bench::sync(move || {
                black_box(send());
            })
        }
        _ => return Err(Fault::new("unknown MQTT benchmark")),
    })
}
