//! Built-in email delivery transports implementing [`crate::Transport`].

pub mod bird;
pub mod ses;

pub mod mailgun;
pub mod mock;
pub mod resend;
pub mod sendgrid;
pub mod smtp;

pub use crate::transports::mailgun::{MailgunConfig, MailgunTransport};
pub use crate::transports::mock::MockTransport;
pub use crate::transports::resend::{ResendConfig, ResendTransport};
pub use crate::transports::sendgrid::{SendGridConfig, SendGridTransport};
pub use crate::transports::smtp::{SmtpConfig, SmtpTransport, parse_smtp_hosts};
pub use bird::{BirdCategory, BirdTransport};
pub use ses::SesTransport;

use crate::{DeliveryStatus, Mail, Recipient, RecipientOutcome, SendOutcome, TransportError};
use std::sync::Arc;
use std::time::Duration;
use utopia_client::{Client, PublicInternet};

fn public_client() -> Client {
    Client::new()
        .with_destinations(Arc::new(PublicInternet::new()))
        .with_timeout(Duration::from_secs(30))
        .with_connect_timeout(Duration::from_secs(10))
        .with_follow_redirects(false)
}

fn content(mail: &Mail) -> &str {
    if mail.html.is_empty() { mail.text.as_deref().unwrap_or_default() } else { &mail.html }
}

fn validate_batch(mail: &Mail, limit: usize) -> Result<(), TransportError> {
    if mail.to.is_empty() || mail.to.len() > limit {
        return Err(TransportError::Rejected(format!("Expected 1 to {limit} To recipients")));
    }
    mail.validate().map_err(|_| TransportError::Rejected("Invalid email".into()))
}

fn outcome(recipient: &Recipient, error: Option<&str>) -> RecipientOutcome {
    RecipientOutcome {
        recipient: recipient.email.clone(),
        status: if error.is_none() { DeliveryStatus::Success } else { DeliveryStatus::Failed },
        error: error.map(str::to_owned),
        code: None,
        permanent: false,
    }
}

fn report(results: Vec<RecipientOutcome>) -> SendOutcome {
    let delivered = results.iter().filter(|r| r.status == DeliveryStatus::Success).count();
    SendOutcome { delivered, results }
}
