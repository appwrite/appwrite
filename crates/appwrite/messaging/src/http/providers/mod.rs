//! Provider reads and PHP-served write declarations.

pub mod delete;
mod fields;
pub mod get;
pub mod list;

pub mod bird_email {
    pub mod create;
    pub mod update;
}
pub mod mailgun {
    pub mod create;
    pub mod update;
}
pub mod resend {
    pub mod create;
    pub mod update;
}
pub mod sendgrid {
    pub mod create;
    pub mod update;
}
pub mod ses {
    pub mod create;
    pub mod update;
}
pub mod smtp {
    pub mod create;
    pub mod update;
}
pub mod bird_sms {
    pub mod create;
    pub mod update;
}
pub mod msg91 {
    pub mod create;
    pub mod update;
}
pub mod telesign {
    pub mod create;
    pub mod update;
}
pub mod telnyx {
    pub mod create;
    pub mod update;
}
pub mod textmagic {
    pub mod create;
    pub mod update;
}
pub mod twilio {
    pub mod create;
    pub mod update;
}
pub mod vonage {
    pub mod create;
    pub mod update;
}
pub mod apns {
    pub mod create;
    pub mod update;
}
pub mod appwrite {
    pub mod create;
    pub mod update;
}
pub mod fcm {
    pub mod create;
    pub mod update;
}
