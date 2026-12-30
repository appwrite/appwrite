//! What the emailed-link routes share: the `redirectValidator` resource as a param validator,
//! and the verification and recovery mail (`Verifications/Email/Create.php`,
//! `Recovery/Create.php`).

use std::sync::Mutex;

use serde_json::Value as Json;
use utopia_validators::object::Validator;

use appwrite_core::mail;
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};

/// The `redirectValidator` resource as a param validator: its description is the reason the
/// last URL was refused.
pub(crate) struct Redirect {
    hosts: Vec<String>,
    schemes: Vec<String>,
    force_https: bool,
    error: Mutex<String>,
}

impl Redirect {
    pub(crate) fn of(context: &Context) -> Self {
        Self::new(context.allowed_hostnames(), context.allowed_schemes(), context.state.config.force_https)
    }

    pub(crate) fn new(hosts: Vec<String>, schemes: Vec<String>, force_https: bool) -> Self {
        Self { hosts, schemes, force_https, error: Mutex::new("Invalid URI.".to_owned()) }
    }

    /// `setAllowedHostnames([...getAllowedHostnames(), $host])`.
    pub(crate) fn allow(&mut self, host: &str) {
        self.hosts.push(host.to_owned());
    }
}

/// Whether `url` may be redirected to (the `redirectValidator` resource).
pub fn allows_redirect(context: &ActionContext<'_>, url: &str) -> bool {
    Redirect::new(context.allowed_hostnames(), context.allowed_schemes(), context.config().force_https)
        .is_valid(&serde_json::Value::from(url))
}

impl Validator for Redirect {
    fn description(&self) -> String {
        self.error.lock().map(|e| e.clone()).unwrap_or_default()
    }

    fn is_valid(&self, value: &Json) -> bool {
        let Json::String(url) = value else { return false };
        match appwrite_core::network::validate_redirect(url, &self.hosts, &self.schemes, self.force_https) {
            Ok(()) => true,
            Err(error) => {
                if let Ok(mut last) = self.error.lock() {
                    *last = error;
                }
                false
            }
        }
    }
}

/// The project's base template for a mail (`smtpBaseTemplate`), or `GENERAL_BAD_REQUEST` when
/// the `FileName` validator refuses it.
pub(crate) fn base_template(context: &ActionContext<'_>) -> Result<String> {
    mail::base_template(context.project())
        .ok_or_else(|| Error::with_message(ErrorType::GeneralBadRequest, "Invalid template path"))
}

pub(crate) use appwrite_core::mail::{LinkMail, link_mail};
