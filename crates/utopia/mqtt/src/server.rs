use crate::{
    Connection, Error, MAX_PACKET_SIZE, Packet, Properties, Result, Store, Subscribers, Value, Version, frame,
};
use std::collections::HashMap;

/// A policy decision. The broker supplies packet identifiers and version-specific reason codes.
pub enum Decision<'a> {
    Connack(u8, Properties<'a>),
    Auth(u8, Properties<'a>),
    Grants(Vec<u8>),
    Ack,
    Ignore,
    Disconnect(u8, Properties<'a>),
    Close,
}

pub trait Handler {
    /// Set the connection prefix during CONNECT. PUBLISH includes matching local subscribers.
    /// On PUBACK the application decides when to call Connection::acknowledge.
    fn handle<'a>(
        &'a mut self,
        connection: &mut Connection,
        packet: &Packet<'a>,
        subscribers: &Subscribers,
    ) -> Result<Decision<'a>>;
    /// Called once on cleanup, including transport loss, timeout and handler errors.
    fn closed(&mut self, _connection: Connection) {}
}

/// Send the optional response before closing. On an error the host must close the transport.
#[derive(Default)]
pub struct Output {
    pub response: Option<Vec<u8>>,
    pub close: bool,
}

/// One broker worker. The host supplies monotonic seconds, transport writes and timer callbacks.
pub struct Server<H> {
    pub handler: H,
    pub max_keep_alive: u16,
    pub max_packet_size: usize,
    connections: HashMap<u64, Connection>,
    store: Store,
}

impl<H: Handler> Server<H> {
    pub fn new(handler: H) -> Self {
        Self {
            handler,
            max_keep_alive: 0,
            max_packet_size: MAX_PACKET_SIZE,
            connections: HashMap::new(),
            store: Store::default(),
        }
    }
    pub fn open(&mut self, fd: u64, now: f64) {
        self.close(fd);
        self.connections.insert(fd, Connection::new(fd, now));
    }
    pub fn connection(&mut self, fd: u64) -> Option<&mut Connection> {
        self.connections.get_mut(&fd)
    }
    pub fn subscribers(&self, prefix: &str, topic: &str) -> Subscribers {
        self.store.subscribers(prefix, topic)
    }
    pub fn unsubscribe(&mut self, topic: &str, fd: u64) {
        self.store.unsubscribe(topic, fd);
    }
    /// Drop local state and ask the transport to close after any MQTT 5 diagnostic.
    pub fn disconnect(&mut self, fd: u64, reason: u8, text: Option<&str>) -> Result<Output> {
        let v = self.connections.get(&fd).ok_or(Error::State)?.version;
        self.close(fd);
        let mut out = Output { close: true, response: None };
        if v == Version::V5 && reason != 0 {
            let mut props = Properties::default();
            if let Some(s) = text.filter(|s| !s.is_empty()) {
                props.0.push((0x1f, Value::Bytes(s.as_bytes())));
            }
            out.response = Some(Packet::Disconnect(reason, props).encode(v)?);
        }
        Ok(out)
    }
    pub fn close(&mut self, fd: u64) {
        if let Some(c) = self.connections.remove(&fd) {
            self.store.close(fd);
            self.handler.closed(c);
        }
    }
    pub fn expire(&mut self, fd: u64, now: f64) -> bool {
        if self.connections.get(&fd).and_then(|c| c.expires_at).is_some_and(|t| t <= now) {
            self.close(fd);
            true
        } else {
            false
        }
    }

    /// Consume one complete packet. Keep the entire buffer on None, otherwise remove the returned byte count.
    pub fn receive(&mut self, fd: u64, bytes: &[u8], now: f64) -> Result<Option<(usize, Output)>> {
        let result = self.dispatch(fd, bytes, now);
        if result.as_ref().is_err() || matches!(&result,Ok(Some((_,o))) if o.close) {
            self.close(fd);
        }
        result
    }
    fn dispatch(&mut self, fd: u64, bytes: &[u8], now: f64) -> Result<Option<(usize, Output)>> {
        let Some((data, _)) = frame(bytes, self.max_packet_size)? else { return Ok(None) };
        let c = self.connections.get_mut(&fd).ok_or(Error::State)?;
        let p = Packet::decode(data, c.version)?;
        let mut out = Output::default();
        if let Packet::Connect(connect) = &p {
            if c.connected {
                out.close = true;
                if c.version == Version::V5 {
                    out.response = Some(Packet::Disconnect(0x82, Properties::default()).encode(c.version)?);
                }
                return Ok(Some((data.len(), out)));
            }
            c.connected = true;
            c.version = connect.version;
            c.clean = connect.clean;
            if !connect.client_id.is_empty() {
                c.client_id = connect.client_id.into();
            }
            let requested = connect.keep_alive;
            c.keep_alive = match (self.max_keep_alive, requested, c.version) {
                (0, _, _) => requested,
                (max, 0, _) => max,
                (max, _, Version::V5) => max.min(requested),
                _ => requested,
            };
        } else if !c.connected || (!c.active && !matches!(p, Packet::Auth(..) | Packet::Disconnect(..))) {
            return Err(Error::State);
        }
        let v = c.version;
        if matches!(p, Packet::Pingreq) {
            out.response = Some(Packet::Pingresp.encode(v)?);
        } else {
            let targets = if let Packet::Publish(msg) = &p {
                self.store.subscribers(&c.prefix, msg.topic)
            } else {
                Subscribers::new()
            };
            if let Packet::Unsubscribe(_, topics, _) = &p {
                for topic in topics {
                    self.store.unsubscribe(topic, fd);
                }
            }
            let decision = self.handler.handle(c, &p, &targets)?;
            out.response = match (&p, decision) {
                (Packet::Disconnect(..), _) | (_, Decision::Close) => {
                    out.close = true;
                    None
                }
                (_, Decision::Disconnect(reason, props)) => {
                    out.close = true;
                    if v == Version::V5 { Some(Packet::Disconnect(reason, props).encode(v)?) } else { None }
                }
                (Packet::Connect(_) | Packet::Auth(..), Decision::Connack(mut reason, mut props)) => {
                    c.active = reason == 0;
                    out.close = !c.active;
                    if v == Version::V3 {
                        reason = match reason {
                            0 => 0,
                            0x86 => 4,
                            0x88 | 0x89 => 3,
                            _ => 5,
                        };
                    } else if c.active
                        && let Packet::Connect(connect) = &p
                        && c.keep_alive != connect.keep_alive
                    {
                        props.0.retain(|pair| pair.0 != 0x13);
                        props.0.push((0x13, Value::Number(c.keep_alive.into())));
                    }
                    Some(Packet::Connack(reason, props).encode(v)?)
                }
                (Packet::Connect(_) | Packet::Auth(..), Decision::Auth(reason, props)) => {
                    Some(Packet::Auth(reason, props).encode(v)?)
                }
                (Packet::Subscribe(id, filters, _), Decision::Grants(mut codes)) => {
                    if codes.len() != filters.len() {
                        return Err(Error::State);
                    }
                    for (&(topic, _), code) in filters.iter().zip(&mut codes) {
                        if *code <= 2 {
                            self.store.subscribe(&c.prefix, &c.client_id, topic, fd, *code)?;
                        } else if v == Version::V3 {
                            *code = 0x80;
                        }
                    }
                    Some(Packet::Suback(*id, &codes, Properties::default()).encode(v)?)
                }
                (Packet::Unsubscribe(id, filters, _), Decision::Ack) => {
                    Some(Packet::Unsuback(*id, &vec![0; filters.len()], Properties::default()).encode(v)?)
                }
                (Packet::Publish(msg), Decision::Ack) if msg.qos == 1 => Some(Packet::Puback(msg.id, 0).encode(v)?),
                (Packet::Publish(msg), Decision::Ack) if msg.qos == 0 => None,
                (Packet::Publish(_) | Packet::Puback(..), Decision::Ignore) => None,
                _ => return Err(Error::State),
            };
        }
        if c.active && !out.close {
            c.expires_at = (c.keep_alive > 0).then(|| now + 1.5 * f64::from(c.keep_alive));
        }
        Ok(Some((data.len(), out)))
    }
}
