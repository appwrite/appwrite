use serde::Serialize;

use crate::{Error, Result};

/// The OpenAPI versions this crate reads, without their patch release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Version {
    /// OpenAPI 3.0.x.
    #[serde(rename = "3.0")]
    V3_0,
    /// OpenAPI 3.1.x.
    #[serde(rename = "3.1")]
    V3_1,
}

impl Version {
    /// The version as a document declares it, without the patch release.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V3_0 => "3.0",
            Self::V3_1 => "3.1",
        }
    }

    /// Reads the `openapi` field of a document, such as `3.1.1`.
    pub fn from_document(version: &str) -> Result<Self> {
        [Self::V3_0, Self::V3_1]
            .into_iter()
            .find(|candidate| {
                version.strip_prefix(candidate.as_str()).is_some_and(|rest| {
                    rest.is_empty()
                        || rest
                            .strip_prefix('.')
                            .is_some_and(|patch| !patch.is_empty() && patch.bytes().all(|byte| byte.is_ascii_digit()))
                })
            })
            .ok_or_else(|| Error::UnsupportedVersion(version.to_owned()))
    }
}
