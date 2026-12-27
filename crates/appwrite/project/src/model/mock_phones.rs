//! The Mock Number model. A project stores its mock numbers in `auths.mockNumbers`.
use appwrite_core::response::{Render, dt};
use serde::Serialize;
use utopia_database::datetime::Timestamp;
use utopia_database::value::{Array, to_text};

pub(crate) const PHONE: &str = "phone";
pub(crate) const OTP: &str = "otp";
pub(crate) const CREATED_AT: &str = "$createdAt";
pub(crate) const UPDATED_AT: &str = "$updatedAt";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MockNumberList {
    pub total: usize,
    pub mock_numbers: Vec<MockNumber>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum MockNumber {
    Current {
        number: String,
        otp: String,
        #[serde(rename = "$createdAt")]
        created_at: String,
        #[serde(rename = "$updatedAt")]
        updated_at: String,
    },
    /// `V23::parseMockNumber()`.
    Legacy { otp: String, phone: String },
}

impl MockNumber {
    pub fn new(stored: &Array, render: Render) -> Self {
        if render.before(1, 9, 2) {
            return Self::Legacy { otp: text(stored, OTP), phone: text(stored, PHONE) };
        }

        Self::listed(stored)
    }

    /// The old formats change a single number, not a list.
    pub fn listed(stored: &Array) -> Self {
        let date = |key: &str| dt(&Timestamp::of(stored.get_str(key)));
        Self::Current {
            number: text(stored, PHONE),
            otp: text(stored, OTP),
            created_at: date(CREATED_AT),
            updated_at: date(UPDATED_AT),
        }
    }
}

pub(crate) fn text(stored: &Array, key: &str) -> String {
    stored.get_str(key).map(to_text).unwrap_or_default()
}
