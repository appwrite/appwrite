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

use crate::{DeliveryFailure, DeliveryStatus, Mail, Recipient, RecipientOutcome, SendOutcome, TransportError};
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

fn request_error(error: utopia_client::Error, multi: bool) -> TransportError {
    use utopia_client::Error;
    // The existing one-recipient worker retries Delivery but acknowledges Unconfirmed.
    if !multi {
        return TransportError::Delivery(DeliveryFailure::new(error.to_string(), false, 0));
    }
    match error {
        Error::Dns(_)
        | Error::Destination(_)
        | Error::InvalidUri(_)
        | Error::InvalidRequest(_)
        | Error::Tls(_)
        | Error::Proxy(_) => TransportError::Delivery(DeliveryFailure::new("Email request was not sent", false, 0)),
        // Connection and Timeout cover both dialing and a lost reply. The
        // client does not expose the phase. Never infer it from error text.
        _ => TransportError::Unconfirmed("Email delivery unconfirmed".into()),
    }
}

fn http_outcome(recipient: &Recipient, error: Option<&str>, code: Option<u16>) -> RecipientOutcome {
    RecipientOutcome {
        recipient: recipient.email.clone(),
        status: if error.is_none() { DeliveryStatus::Success } else { DeliveryStatus::Failed },
        error: error.map(str::to_owned),
        code: code.filter(|_| error.is_some()),
        permanent: error.is_some() && matches!(code, Some(400 | 401 | 403 | 404 | 413 | 422)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use utopia_client::Error;

    #[test]
    fn batch_handshake_failures_are_retryable_without_provider_details() {
        for error in [Error::Tls("private".into()), Error::Proxy("private".into())] {
            let TransportError::Delivery(failure) = request_error(error, true) else {
                panic!("handshake failed before dispatch");
            };
            assert!(!failure.permanent);
            assert_eq!(failure.code, 0);
            assert!(!failure.message.contains("private"));
        }
    }

    #[test]
    fn only_ambiguous_batch_errors_are_unconfirmed() {
        for error in [
            Error::Dns("private".into()),
            Error::Destination("private".into()),
            Error::InvalidUri("private".into()),
            Error::InvalidRequest("private".into()),
        ] {
            let failure = request_error(error, true);
            assert!(!failure.to_string().contains("private"));
            assert!(matches!(failure, TransportError::Delivery(_)));
        }
        for error in [Error::Timeout("private".into()), Error::Connection("private".into())] {
            assert!(matches!(request_error(error, true), TransportError::Unconfirmed(_)));
        }
    }
}
