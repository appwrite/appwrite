//! Provider reads and PHP-served write declarations.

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
