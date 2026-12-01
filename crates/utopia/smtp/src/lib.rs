//! Async RFC 5321 SMTP client and RFC 5322/MIME message builder, mirroring `Utopia\SMTP`.

mod address;
mod client;
mod error;
pub mod mime;
mod reply;

pub use crate::address::{Address, Envelope};
pub use crate::client::{Authenticator, Client, Encryption, SendResult, Target, Timeouts, Tls};
pub use crate::error::{Error, Result};
pub use crate::mime::{Attachment, Message};
pub use crate::reply::{Capabilities, Outcome, Reply};
