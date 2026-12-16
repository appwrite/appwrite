use crate::{Error, Result};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Version {
    V3 = 4,
    V5 = 5,
}
use Version::{V3, V5};

/// A property value in wire order. Strings and binary data share a length prefix.
#[derive(Clone, PartialEq, Eq)]
pub enum Value<'a> {
    Number(u32),
    Bytes(&'a [u8]),
    Pair(&'a str, &'a str),
}
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Properties<'a>(pub Vec<(u8, Value<'a>)>);
impl<'a> Properties<'a> {
    pub fn get(&self, id: u8) -> Option<&Value<'a>> {
        self.0.iter().find(|p| p.0 == id).map(|p| &p.1)
    }
    /// The last value wins for repeated user keys, as in Properties::user.
    pub fn user(&self) -> std::collections::HashMap<&'a str, &'a str> {
        self.0
            .iter()
            .filter_map(|p| match p.1 {
                Value::Pair(k, v) => Some((k, v)),
                _ => None,
            })
            .collect()
    }
    fn write(&self, out: &mut Vec<u8>) -> Result<()> {
        if self.0.is_empty() {
            out.push(0);
            return Ok(());
        }
        let mut b = Vec::new();
        for &(id, ref v) in &self.0 {
            b.push(id);
            match (id, v) {
                (1 | 0x17 | 0x19 | 0x24 | 0x25 | 0x28..=0x2a, Value::Number(n)) => {
                    b.push((*n).try_into().map_err(|_| Error::TooLarge)?)
                }
                (0x13 | 0x21..=0x23, Value::Number(n)) => short(&mut b, *n as usize)?,
                (2 | 0x11 | 0x18 | 0x27, Value::Number(n)) => b.extend(n.to_be_bytes()),
                (11, Value::Number(n)) => variable(&mut b, *n as usize)?,
                (3 | 8 | 9 | 0x12 | 0x15 | 0x16 | 0x1a | 0x1c | 0x1f, Value::Bytes(s)) => string(&mut b, s)?,
                (0x26, Value::Pair(k, v)) => {
                    string(&mut b, k.as_bytes())?;
                    string(&mut b, v.as_bytes())?;
                }
                _ => return Err(Error::Malformed),
            }
        }
        variable(out, b.len())?;
        out.extend(b);
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Will<'a> {
    pub topic: &'a str,
    pub payload: &'a [u8],
    pub qos: u8,
    pub retain: bool,
    pub properties: Properties<'a>,
}
#[derive(Clone, PartialEq, Eq)]
pub struct Connect<'a> {
    pub version: Version,
    pub client_id: &'a str,
    pub clean: bool,
    pub keep_alive: u16,
    pub username: Option<&'a str>,
    pub password: Option<&'a [u8]>,
    pub will: Option<Will<'a>>,
    pub properties: Properties<'a>,
}
#[derive(Clone, PartialEq, Eq)]
pub struct Publish<'a> {
    pub topic: &'a str,
    pub payload: &'a [u8],
    pub qos: u8,
    pub dup: bool,
    pub retain: bool,
    pub id: u16,
    pub properties: Properties<'a>,
}
#[derive(Clone, PartialEq, Eq)]
pub enum Packet<'a> {
    Connect(Connect<'a>),
    Connack(u8, Properties<'a>),
    Auth(u8, Properties<'a>),
    Subscribe(u16, Vec<(&'a str, u8)>, Properties<'a>),
    Suback(u16, &'a [u8], Properties<'a>),
    Unsubscribe(u16, Vec<&'a str>, Properties<'a>),
    Unsuback(u16, &'a [u8], Properties<'a>),
    Publish(Publish<'a>),
    Puback(u16, u8),
    Pingreq,
    Pingresp,
    Disconnect(u8, Properties<'a>),
}

fn short(b: &mut Vec<u8>, n: usize) -> Result<()> {
    b.extend(u16::try_from(n).map_err(|_| Error::TooLarge)?.to_be_bytes());
    Ok(())
}
fn string(b: &mut Vec<u8>, s: &[u8]) -> Result<()> {
    short(b, s.len())?;
    b.extend_from_slice(s);
    Ok(())
}
fn variable(b: &mut Vec<u8>, mut n: usize) -> Result<()> {
    if n > 268_435_455 {
        return Err(Error::TooLarge);
    }
    while n >= 128 {
        b.push(n as u8 | 128);
        n >>= 7;
    }
    b.push(n as u8);
    Ok(())
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (s, rest) = self.0.split_at_checked(n).ok_or(Error::Incomplete)?;
        self.0 = rest;
        Ok(s)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn short(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn id(&mut self) -> Result<u16> {
        let id = self.short()?;
        if id == 0 { Err(Error::Malformed) } else { Ok(id) }
    }
    fn variable(&mut self) -> Result<usize> {
        let mut n = 0;
        for shift in [0, 7, 14, 21] {
            let b = self.byte()?;
            n |= usize::from(b & 127) << shift;
            if b < 128 {
                return Ok(n);
            }
        }
        Err(Error::Malformed)
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        let n = self.short()?;
        self.take(n.into())
    }
    fn text(&mut self) -> Result<&'a str> {
        let s = std::str::from_utf8(self.bytes()?).map_err(|_| Error::Malformed)?;
        if s.contains('\0') {
            return Err(Error::Malformed);
        }
        Ok(s)
    }
    fn properties(&mut self, v: Version) -> Result<Properties<'a>> {
        let mut props = Properties::default();
        if v == V3 {
            return Ok(props);
        }
        let n = self.variable()?;
        let mut r = Reader(self.take(n)?);
        while !r.0.is_empty() {
            let id = r.byte()?;
            let value = match id {
                1 | 0x17 | 0x19 | 0x24 | 0x25 | 0x28..=0x2a => Value::Number(r.byte()?.into()),
                0x13 | 0x21..=0x23 => Value::Number(r.short()?.into()),
                2 | 0x11 | 0x18 | 0x27 => Value::Number(u32::from_be_bytes(r.take(4)?.try_into().unwrap())),
                11 => Value::Number(r.variable()? as u32),
                3 | 8 | 0x12 | 0x15 | 0x1a | 0x1c | 0x1f => Value::Bytes(r.text()?.as_bytes()),
                9 | 0x16 => Value::Bytes(r.bytes()?),
                0x26 => Value::Pair(r.text()?, r.text()?),
                _ => return Err(Error::Unsupported),
            };
            props.0.push((id, value));
        }
        Ok(props)
    }
    fn connect(&mut self) -> Result<Connect<'a>> {
        if self.bytes()? != b"MQTT" {
            return Err(Error::Unsupported);
        }
        let version = match self.byte()? {
            4 => V3,
            5 => V5,
            _ => return Err(Error::Unsupported),
        };
        let f = self.byte()?;
        if f & 1 != 0 || f & 24 == 24 || (f & 4 == 0 && f & 56 != 0) {
            return Err(Error::Malformed);
        }
        let keep_alive = self.short()?;
        let properties = self.properties(version)?;
        let client_id = self.text()?;
        let will = if f & 4 != 0 {
            Some(Will {
                properties: self.properties(version)?,
                topic: self.text()?,
                payload: self.bytes()?,
                qos: (f >> 3) & 3,
                retain: f & 32 != 0,
            })
        } else {
            None
        };
        let username = (f & 128 != 0).then(|| self.text()).transpose()?;
        let password = (f & 64 != 0).then(|| self.bytes()).transpose()?;
        Ok(Connect { version, client_id, clean: f & 2 != 0, keep_alive, username, password, will, properties })
    }
}

/// Return one complete frame and its remainder. None means retain all input for the next read.
pub fn frame(input: &[u8], limit: usize) -> Result<Option<(&[u8], &[u8])>> {
    if input.len() < 2 {
        return Ok(None);
    }
    let mut r = Reader(&input[1..]);
    let n = match r.variable() {
        Err(Error::Incomplete) => return Ok(None),
        other => other?,
    };
    let size = input.len() - r.0.len() + n;
    if size > limit {
        return Err(Error::TooLarge);
    }
    Ok(input.split_at_checked(size))
}

impl<'a> Packet<'a> {
    /// Decode exactly one frame. CONNECT determines its own protocol level.
    pub fn decode(data: &'a [u8], v: Version) -> Result<Self> {
        let mut r = Reader(data);
        let tag = r.byte()?;
        let len = r.variable()?;
        if len != r.0.len() {
            return Err(Error::Malformed);
        }
        let packet = match tag {
            0x10 => Self::Connect(r.connect()?),
            0x20 => {
                r.byte()?;
                Self::Connack(r.byte()?, r.properties(v)?)
            }
            0x30..=0x3f => {
                let qos = (tag >> 1) & 3;
                if qos == 3 {
                    return Err(Error::Malformed);
                }
                let topic = r.text()?;
                let id = if qos > 0 { r.id()? } else { 0 };
                let properties = r.properties(v)?;
                return Ok(Self::Publish(Publish {
                    topic,
                    payload: r.0,
                    qos,
                    id,
                    dup: tag & 8 != 0,
                    retain: tag & 1 != 0,
                    properties,
                }));
            }
            0x40 => {
                let id = r.id()?;
                let reason = if v == V5 && !r.0.is_empty() { r.byte()? } else { 0 };
                if v == V5 && !r.0.is_empty() {
                    r.properties(v)?;
                }
                Self::Puback(id, reason)
            }
            0x82 => {
                let id = r.id()?;
                let props = r.properties(v)?;
                let mut filters = Vec::new();
                while !r.0.is_empty() {
                    let topic = r.text()?;
                    let qos = r.byte()? & 3;
                    if qos == 3 {
                        return Err(Error::Malformed);
                    }
                    filters.push((topic, qos));
                }
                if filters.is_empty() {
                    return Err(Error::Malformed);
                }
                Self::Subscribe(id, filters, props)
            }
            0xa2 => {
                let id = r.id()?;
                let props = r.properties(v)?;
                let mut filters = Vec::new();
                while !r.0.is_empty() {
                    filters.push(r.text()?);
                }
                if filters.is_empty() {
                    return Err(Error::Malformed);
                }
                Self::Unsubscribe(id, filters, props)
            }
            0x90 | 0xb0 => {
                let id = r.id()?;
                let props = r.properties(v)?;
                return Ok(if tag == 0x90 { Self::Suback(id, r.0, props) } else { Self::Unsuback(id, r.0, props) });
            }
            0xc0 => Self::Pingreq,
            0xd0 => Self::Pingresp,
            0xe0 | 0xf0 => {
                if tag == 0xf0 && v != V5 {
                    return Err(Error::Unsupported);
                }
                let reason = if r.0.is_empty() { 0 } else { r.byte()? };
                let props = if r.0.is_empty() { Properties::default() } else { r.properties(v)? };
                if tag == 0xf0 { Self::Auth(reason, props) } else { Self::Disconnect(reason, props) }
            }
            _ => return Err(Error::Unsupported),
        };
        if !r.0.is_empty() {
            return Err(Error::Malformed);
        }
        Ok(packet)
    }
    /// Encode the packet using the negotiated version. CONNECT uses its own version.
    pub fn encode(&self, v: Version) -> Result<Vec<u8>> {
        let capacity = if let Self::Publish(p) = self { p.topic.len() + p.payload.len() + 16 } else { 64 };
        let mut b = Vec::with_capacity(capacity);
        b.extend([0, 0]);
        let tag = match self {
            Self::Connect(c) => {
                string(&mut b, b"MQTT")?;
                let mut flags =
                    u8::from(c.clean) << 1 | u8::from(c.username.is_some()) << 7 | u8::from(c.password.is_some()) << 6;
                if let Some(w) = &c.will {
                    if w.qos > 2 {
                        return Err(Error::Malformed);
                    }
                    flags |= 4 | w.qos << 3 | u8::from(w.retain) << 5;
                }
                b.extend([c.version as u8, flags]);
                b.extend(c.keep_alive.to_be_bytes());
                if c.version == V5 {
                    c.properties.write(&mut b)?
                }
                string(&mut b, c.client_id.as_bytes())?;
                if let Some(w) = &c.will {
                    if c.version == V5 {
                        w.properties.write(&mut b)?
                    }
                    string(&mut b, w.topic.as_bytes())?;
                    string(&mut b, w.payload)?;
                }
                if let Some(u) = c.username {
                    string(&mut b, u.as_bytes())?
                }
                if let Some(p) = c.password {
                    string(&mut b, p)?
                }
                0x10
            }
            Self::Connack(code, props) => {
                b.extend([0, *code]);
                if v == V5 {
                    props.write(&mut b)?
                }
                0x20
            }
            Self::Publish(p) => {
                if p.qos > 2 {
                    return Err(Error::Malformed);
                }
                string(&mut b, p.topic.as_bytes())?;
                if p.qos > 0 {
                    packet_id(&mut b, p.id)?;
                }
                if v == V5 {
                    p.properties.write(&mut b)?
                }
                b.extend_from_slice(p.payload);
                0x30 | p.qos << 1 | u8::from(p.dup && p.qos > 0) << 3 | u8::from(p.retain)
            }
            Self::Puback(id, reason) => {
                packet_id(&mut b, *id)?;
                if *reason != 0 {
                    if v == V3 {
                        return Err(Error::Unsupported);
                    }
                    b.push(*reason);
                }
                0x40
            }
            Self::Subscribe(id, filters, props) => {
                packet_id(&mut b, *id)?;
                if v == V5 {
                    props.write(&mut b)?
                }
                if filters.is_empty() {
                    return Err(Error::Malformed);
                }
                for &(s, qos) in filters {
                    if qos > 2 {
                        return Err(Error::Malformed);
                    }
                    string(&mut b, s.as_bytes())?;
                    b.push(qos);
                }
                0x82
            }
            Self::Unsubscribe(id, filters, props) => {
                packet_id(&mut b, *id)?;
                if v == V5 {
                    props.write(&mut b)?
                }
                if filters.is_empty() {
                    return Err(Error::Malformed);
                }
                for s in filters {
                    string(&mut b, s.as_bytes())?;
                }
                0xa2
            }
            Self::Suback(id, codes, props) | Self::Unsuback(id, codes, props) => {
                packet_id(&mut b, *id)?;
                let sub = matches!(self, Self::Suback(..));
                if v == V5 {
                    props.write(&mut b)?
                }
                if sub || v == V5 {
                    b.extend_from_slice(codes);
                }
                if sub { 0x90 } else { 0xb0 }
            }
            Self::Pingreq => 0xc0,
            Self::Pingresp => 0xd0,
            Self::Disconnect(code, props) | Self::Auth(code, props) => {
                if v == V5 {
                    b.push(*code);
                    props.write(&mut b)?
                }
                if matches!(self, Self::Disconnect(..)) {
                    0xe0
                } else if v == V5 {
                    0xf0
                } else {
                    return Err(Error::Unsupported);
                }
            }
        };
        b[0] = tag;
        let size = b.len() - 2;
        if size < 128 {
            b[1] = size as u8;
        } else {
            let mut length = Vec::with_capacity(4);
            variable(&mut length, size)?;
            b.splice(1..2, length);
        }
        Ok(b)
    }
}
fn packet_id(b: &mut Vec<u8>, id: u16) -> Result<()> {
    if id == 0 {
        return Err(Error::Malformed);
    }
    b.extend(id.to_be_bytes());
    Ok(())
}
