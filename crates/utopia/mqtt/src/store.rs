use crate::{Error, Result};
use std::collections::{HashMap, HashSet};

pub type Subscribers = HashMap<u64, u8>;

#[derive(Default)]
struct Node {
    children: HashMap<String, usize>,
    grants: Subscribers,
}

struct Identity {
    prefix: String,
    user: String,
    filters: HashSet<String>,
}

/// A subscription trie per prefix. Node indices allow iterative pruning even for deep topics.
pub struct Store {
    nodes: Vec<Node>,
    free: Vec<usize>,
    clients: HashMap<u64, Identity>,
}

impl Default for Store {
    fn default() -> Self {
        Self { nodes: vec![Node::default()], free: Vec::new(), clients: HashMap::new() }
    }
}

impl Store {
    pub fn subscribe(&mut self, prefix: &str, user: &str, filter: &str, fd: u64, qos: u8) -> Result<()> {
        if qos > 2 || filter.is_empty() {
            return Err(Error::Malformed);
        }
        let mut levels = filter.split('/').peekable();
        while let Some(level) = levels.next() {
            if level.contains('#') && (level != "#" || levels.peek().is_some()) || level.contains('+') && level != "+" {
                return Err(Error::Malformed);
            }
        }
        if self.clients.get(&fd).is_some_and(|c| c.prefix != prefix || c.user != user) {
            self.close(fd);
        }
        let client = self.clients.entry(fd).or_insert_with(|| Identity {
            prefix: prefix.into(),
            user: user.into(),
            filters: HashSet::new(),
        });
        client.filters.insert(filter.into());
        let mut node = 0;
        for level in std::iter::once(prefix).chain(filter.split('/')) {
            node = if let Some(&next) = self.nodes[node].children.get(level) {
                next
            } else {
                let next = self.free.pop().unwrap_or_else(|| {
                    self.nodes.push(Node::default());
                    self.nodes.len() - 1
                });
                self.nodes[node].children.insert(level.into(), next);
                next
            };
        }
        self.nodes[node].grants.insert(fd, qos);
        Ok(())
    }

    pub fn unsubscribe(&mut self, filter: &str, fd: u64) {
        let Some(client) = self.clients.get_mut(&fd) else { return };
        if !client.filters.remove(filter) {
            return;
        }
        let prefix = client.prefix.clone();
        if client.filters.is_empty() {
            self.clients.remove(&fd);
        }
        self.remove(&prefix, filter, fd);
    }
    fn remove(&mut self, prefix: &str, filter: &str, fd: u64) {
        let mut path = Vec::new();
        let mut node = 0;
        for level in std::iter::once(prefix).chain(filter.split('/')) {
            path.push((node, level));
            node = self.nodes[node].children[level];
        }
        self.nodes[node].grants.remove(&fd);
        for (parent, level) in path.into_iter().rev() {
            if !self.nodes[node].children.is_empty() || !self.nodes[node].grants.is_empty() {
                break;
            }
            self.nodes[parent].children.remove(level);
            self.free.push(node);
            node = parent;
        }
    }

    pub fn close(&mut self, fd: u64) {
        if let Some(client) = self.clients.remove(&fd) {
            for filter in client.filters {
                self.remove(&client.prefix, &filter, fd);
            }
        }
    }

    /// Match each descriptor once at its highest granted QoS. Root wildcards exclude system topics.
    pub fn subscribers(&self, prefix: &str, topic: &str) -> Subscribers {
        let mut out = Subscribers::new();
        let Some(&root) = self.nodes[0].children.get(prefix) else { return out };
        let mut collect = |node: usize| {
            let grants = &self.nodes[node].grants;
            // Keep the first matching map's buckets. Only overlaps need a QoS comparison.
            if out.is_empty() {
                out.clone_from(grants);
                return;
            }
            for (&fd, &qos) in grants {
                out.entry(fd).and_modify(|q| *q = (*q).max(qos)).or_insert(qos);
            }
        };
        let mut stack = vec![(root, Some(topic))];
        while let Some((idx, rest)) = stack.pop() {
            let children = &self.nodes[idx].children;
            let system = idx == root && topic.starts_with('$');
            if !system && let Some(&hash) = children.get("#") {
                collect(hash);
            }
            let Some(rest) = rest else {
                collect(idx);
                continue;
            };
            let (level, next) = rest.split_once('/').map_or((rest, None), |(a, b)| (a, Some(b)));
            if !system && let Some(&plus) = children.get("+") {
                stack.push((plus, next));
            }
            if level != "+"
                && level != "#"
                && let Some(&exact) = children.get(level)
            {
                stack.push((exact, next));
            }
        }
        out
    }
}
