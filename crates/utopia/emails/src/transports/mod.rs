//! Built-in email delivery transports implementing [`crate::Transport`].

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

use crate::{DeliveryStatus, Recipient, RecipientOutcome, SendOutcome};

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
