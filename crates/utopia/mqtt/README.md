# utopia-mqtt

Transport-independent MQTT 3.1.1 and MQTT 5 broker primitives for Rust. The packet set follows the PHP Utopia MQTT broker. It covers QoS 0 and QoS 1 delivery. A complete QoS 2 exchange is outside this package.

## Read a stream

```rust
use utopia_mqtt::{frame, Packet, Version, MAX_PACKET_SIZE};

let bytes = [0xc0, 0, 0xc0];
let (first, tail) = frame(&bytes, MAX_PACKET_SIZE).unwrap().unwrap();
assert!(matches!(Packet::decode(first, Version::V5), Ok(Packet::Pingreq)));
assert_eq!(tail, &[0xc0]);
```

A host calls `Server::open` when a transport starts. Feed TCP bytes or WebSocket payloads to `receive`, removing exactly the returned byte count. Retain the incomplete tail on `None`. Write the optional response before acting on `close`. Close on error. Use monotonic seconds throughout, call `expire` at each connection deadline and call `close` on transport loss.

## Policy and delivery

Implement `Handler` to decide CONNECT, AUTH, grants, publication and acknowledgement. Set a routing prefix on the connection before granting subscriptions. PUBLISH passes the matching descriptor and maximum granted QoS for each local subscriber. The host owns delivery and persistence. Record an outgoing QoS 1 sequence with `Connection::publish`, then use `acknowledge` to advance its contiguous cursor. A handler can request a close without sending a grant.

The host provides transport, TLS, metrics and scheduling. No listener or application routing starts inside the crate. Packet values borrow input bytes, including credentials and binary data. Avoid logging frames.

## License

BSD-3-Clause. See [LICENSE](LICENSE).
