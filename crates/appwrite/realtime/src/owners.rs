//! Open sockets per project and owner on this server (PHP: Realtime::addConnection).

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

const PER_USER: usize = 32;
const PER_ADDRESS: usize = 128;

pub(crate) struct Full;

#[derive(Eq, Hash, PartialEq)]
enum Owner {
    User(String),
    Guest(IpAddr),
}

impl Owner {
    fn guest(address: IpAddr) -> Self {
        // A mapped IPv4 address counts with its IPv4 form. For IPv6 count the whole /64.
        Self::Guest(match address.to_canonical() {
            IpAddr::V4(address) => IpAddr::V4(address),
            IpAddr::V6(address) => IpAddr::V6((u128::from(address) & (u128::MAX << 64)).into()),
        })
    }
}

type Key = (String, Owner);

#[derive(Default)]
pub(crate) struct Owners {
    counts: Mutex<HashMap<Arc<Key>, usize>>,
}

/// Held from admission through close. Refusing the open later also releases its place.
pub(crate) struct Place {
    owners: Arc<Owners>,
    key: Arc<Key>,
}

impl Owners {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Arc<Key>, usize>> {
        self.counts.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn admit(
        self: &Arc<Self>,
        project: &str,
        user: Option<&str>,
        address: &str,
    ) -> Result<Option<Place>, Full> {
        let (owner, limit) = match user {
            Some(id) => (Owner::User(id.to_owned()), PER_USER),
            None => {
                let Ok(address) = address.parse() else { return Ok(None) };
                (Owner::guest(address), PER_ADDRESS)
            }
        };
        let key = Arc::new((project.to_owned(), owner));
        let mut counts = self.lock();
        let count = counts.entry(key.clone()).or_default();
        if *count >= limit {
            return Err(Full);
        }
        *count += 1;
        Ok(Some(Place { owners: self.clone(), key }))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut counts = self.owners.lock();
        if let Some(count) = counts.get_mut(&self.key) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.key);
            }
        }
    }
}
