//! Built-in email delivery transports implementing [`crate::Transport`].

pub mod bird;
pub mod mailgun;
pub mod mock;
pub mod resend;
pub mod sendgrid;
pub mod ses;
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
use utopia_client::{Bytes, Client, PublicInternet, RequestBuilder, Response, SendError};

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

async fn send_request(request: RequestBuilder<'_>, multi: bool) -> Result<Response<Bytes>, TransportError> {
    if multi { request.send_tracked().await.map_err(batch_error) } else { request.send().await.map_err(single_error) }
}

// The existing one-recipient worker retries Delivery but acknowledges Unconfirmed.
fn single_error(_error: utopia_client::Error) -> TransportError {
    TransportError::Delivery(DeliveryFailure::new("Email request failed", false, 0))
}

// Never include the response body. Providers can echo addresses and content.
fn single_http_error(status: u16) -> TransportError {
    if matches!(status, 400 | 422) {
        return TransportError::Rejected("Email request rejected".into());
    }
    let permanent = matches!(status, 401 | 403 | 404 | 413);
    TransportError::Delivery(DeliveryFailure::new("Email delivery failed", permanent, status))
}

fn batch_error(error: SendError) -> TransportError {
    match error {
        SendError::NotSent(_) => TransportError::Delivery(DeliveryFailure::new("Email request was not sent", false, 0)),
        SendError::Unconfirmed(_) => TransportError::Unconfirmed("Email delivery unconfirmed".into()),
    }
}

/// Only for multi-recipient mail, including separate requests for each attachment copy.
/// A gateway can fail after acceptance. Only 429 and 503 explicitly refuse a
/// throttled or unavailable send and allow retry among these transient responses.
fn batch_http_outcome(recipient: &Recipient, error: Option<&str>, code: Option<u16>) -> RecipientOutcome {
    if matches!(code, Some(500..=599)) && code != Some(503) {
        return unconfirmed(recipient, code);
    }
    http_outcome(recipient, error, code)
}

fn not_sent(recipient: &Recipient) -> RecipientOutcome {
    batch_http_outcome(recipient, Some("Email request was not sent"), None)
}

fn unconfirmed(recipient: &Recipient, code: Option<u16>) -> RecipientOutcome {
    RecipientOutcome {
        recipient: recipient.email.clone(),
        status: DeliveryStatus::Unconfirmed,
        error: Some("Email delivery unconfirmed".into()),
        code,
        permanent: false,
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
    fn batch_tls_and_proxy_errors_do_not_prove_the_request_was_unsent() {
        for error in [Error::Tls("private".into()), Error::Proxy("private".into())] {
            let TransportError::Unconfirmed(message) = batch_error(SendError::Unconfirmed(error)) else {
                panic!("a lost reply must not cause another send");
            };
            assert!(!message.contains("private"));
        }
        let TransportError::Delivery(failure) = single_error(Error::Tls("private".into())) else {
            panic!("preserve the single-recipient worker's retry");
        };
        assert!(!failure.permanent);
        assert_eq!(failure.code, 0);
    }

    #[test]
    fn only_ambiguous_batch_errors_are_unconfirmed() {
        for error in [
            Error::Connection("private".into()),
            Error::Tls("private".into()),
            Error::Proxy("private".into()),
            Error::Dns("private".into()),
            Error::Destination("private".into()),
            Error::InvalidUri("private".into()),
            Error::InvalidRequest("private".into()),
        ] {
            let failure = batch_error(SendError::NotSent(error));
            assert!(!failure.to_string().contains("private"));
            assert!(matches!(failure, TransportError::Delivery(_)));
        }
        for error in
            [Error::Timeout("private".into()), Error::Connection("private".into()), Error::Dns("private".into())]
        {
            assert!(matches!(batch_error(SendError::Unconfirmed(error)), TransportError::Unconfirmed(_)));
        }
    }
}
