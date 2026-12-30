//! Public fields of the Project models.
mod keys;
pub(crate) mod mock_phones;
mod platforms;
mod policies;
mod templates;
mod variables;
mod videos;

pub(crate) use keys::{EphemeralKey, Key, KeyList, KeyRow};
pub(crate) use platforms::{Platform, PlatformList, PlatformRow};
pub(crate) use policies::{Policy, PolicyList};
pub(crate) use templates::{EmailTemplate, EmailTemplateList, key as template_key, stored as stored_templates};
pub(crate) use variables::{Variable, VariableList, VariableRow};
pub(crate) use videos::{VideoProfile, VideoProfileList};
