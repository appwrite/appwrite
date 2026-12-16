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

use crate::{DeliveryFailure, DeliveryStatus, Recipient, RecipientOutcome, SendOutcome, TransportError};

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

fn report(results: Vec<RecipientOutcome>) -> SendOutcome {
    let delivered = results.iter().filter(|r| r.status == DeliveryStatus::Success).count();
    SendOutcome { delivered, results }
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
