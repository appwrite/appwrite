//! Built-in email delivery providers.

pub mod mailgun;
pub mod mock;
pub mod resend;
pub mod sendgrid;
pub mod smtp;

pub use crate::providers::mailgun::{MailgunConfig, MailgunProvider};
pub use crate::providers::mock::MockProvider;
pub use crate::providers::resend::{ResendConfig, ResendProvider};
pub use crate::providers::sendgrid::{SendGridConfig, SendGridProvider};
pub use crate::providers::smtp::{SmtpConfig, SmtpProvider, parse_smtp_hosts};
