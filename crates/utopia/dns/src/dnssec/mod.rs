//! DNSSEC: a zone's key, and answers signed as they are made.

mod key;
mod signer;

pub use key::Key;
pub use signer::Signer;
