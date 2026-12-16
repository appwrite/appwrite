use crate::{Error, Packet, Publish, Result, Version};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Cursor {
    position: i64,
    resumed: bool,
    pending: HashSet<i64>,
}
impl Cursor {
    fn fold(&mut self) {
        while let Some(next) = self.position.checked_add(1) {
            if !self.pending.remove(&next) {
                break;
            }
            self.position = next;
        }
    }
}

pub struct Delivery {
    pub topic: String,
    pub sequence: i64,
    pub cursor: i64,
}

/// State owned by one open transport. The handler sets the routing prefix.
pub struct Connection {
    pub fd: u64,
    pub prefix: String,
    pub client_id: String,
    pub version: Version,
    pub clean: bool,
    pub keep_alive: u16,
    pub expires_at: Option<f64>,
    pub(crate) connected: bool,
    pub(crate) active: bool,
    next: u16,
    inflight: HashMap<u16, (String, i64)>,
    cursors: HashMap<String, Cursor>,
}

impl Connection {
    pub fn new(fd: u64, now: f64) -> Self {
        Self {
            fd,
            prefix: String::new(),
            client_id: format!("mqtt_{fd}"),
            version: Version::V3,
            clean: true,
            keep_alive: 0,
            expires_at: Some(now + 30.),
            connected: false,
            active: false,
            next: 0,
            inflight: HashMap::new(),
            cursors: HashMap::new(),
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn next_packet_id(&mut self) -> Result<u16> {
        for _ in 0..u16::MAX {
            self.next = self.next % u16::MAX + 1;
            if !self.inflight.contains_key(&self.next) {
                return Ok(self.next);
            }
        }
        Err(Error::Exhausted)
    }
    pub fn resume(&mut self, topic: &str, position: i64) {
        let c = self.cursors.entry(topic.to_owned()).or_default();
        c.position = position;
        c.resumed = true;
    }
    pub fn raise(&mut self, topic: &str, position: i64) {
        let c = self.cursors.entry(topic.to_owned()).or_insert_with(|| Cursor { position, ..Default::default() });
        c.position = c.position.max(position);
        c.pending.retain(|seq| *seq > c.position);
        c.resumed = true;
        c.fold();
    }
    pub fn resumed(&self, topic: &str) -> bool {
        self.cursors.get(topic).is_some_and(|c| c.resumed)
    }
    pub fn cursor(&self, topic: &str) -> Option<i64> {
        self.cursors.get(topic).map(|c| c.position)
    }
    pub fn track(&mut self, id: u16, topic: &str, sequence: i64) -> Result<()> {
        if id == 0 || self.inflight.contains_key(&id) {
            return Err(Error::State);
        }
        self.inflight.insert(id, (topic.into(), sequence));
        self.cursors
            .entry(topic.into())
            .or_insert_with(|| Cursor { position: sequence.saturating_sub(1), ..Default::default() });
        Ok(())
    }
    pub fn acknowledge(&mut self, id: u16) -> Option<Delivery> {
        let (topic, sequence) = self.inflight.remove(&id)?;
        let c = self.cursors.get_mut(&topic)?;
        if sequence > c.position {
            c.pending.insert(sequence);
            c.fold();
        }
        Some(Delivery { topic, sequence, cursor: c.position })
    }
    /// Build one delivery. The host writes it once or closes this connection on failure.
    pub fn publish(
        &mut self,
        topic: &str,
        payload: &[u8],
        qos: u8,
        dup: bool,
        sequence: Option<i64>,
    ) -> Result<Vec<u8>> {
        let id = if qos == 0 { 0 } else { self.next_packet_id()? };
        let bytes =
            Packet::Publish(Publish { topic, payload, qos, id, dup, retain: false, properties: Default::default() })
                .encode(self.version)?;
        if qos == 1
            && let Some(seq) = sequence
        {
            self.track(id, topic, seq)?;
        }
        Ok(bytes)
    }
}
