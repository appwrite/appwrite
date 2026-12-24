//! Public fields of the Project models.
mod platforms;
mod policies;
mod templates;
mod videos;

pub(crate) use platforms::{Platform, PlatformList, PlatformRow};
pub(crate) use policies::{Policy, PolicyList};
pub(crate) use templates::{EmailTemplate, EmailTemplateList, key as template_key, stored as stored_templates};
pub(crate) use videos::{VideoProfile, VideoProfileList};
