//! `Modules/Messaging/Http/Messages`.

pub mod delete;
pub mod email {
    pub mod create;
    pub mod update;
}
mod fields;
mod files;
pub mod get;
pub mod push {
    pub mod create;
    pub mod update;
}
pub mod sms {
    pub mod create;
    pub mod update;
}
pub mod list;
pub mod targets;
mod write;
