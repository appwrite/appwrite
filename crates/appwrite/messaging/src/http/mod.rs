//! HTTP actions, one file per route (`Modules/Messaging/Http`).

pub mod messages;
pub mod providers;
pub mod topics;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Providers
    providers::mailgun::create::ROUTE,
    providers::mailgun::update::ROUTE,
    providers::sendgrid::create::ROUTE,
    providers::sendgrid::update::ROUTE,
    providers::ses::create::ROUTE,
    providers::ses::update::ROUTE,
    providers::resend::create::ROUTE,
    providers::resend::update::ROUTE,
    providers::smtp::create::ROUTE,
    providers::smtp::update::ROUTE,
    providers::bird_email::create::ROUTE,
    providers::bird_email::update::ROUTE,
    providers::list::ROUTE,
    providers::get::ROUTE,
    // Topics
    topics::list::ROUTE,
    topics::get::ROUTE,
    // Subscribers
    topics::subscribers::list::ROUTE,
    topics::subscribers::get::ROUTE,
    // Messages
    messages::list::ROUTE,
    messages::targets::list::ROUTE,
    messages::get::ROUTE,
];
