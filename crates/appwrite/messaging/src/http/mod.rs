//! HTTP actions, one file per route (`Modules/Messaging/Http`).

mod fields;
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
    providers::msg91::create::ROUTE,
    providers::msg91::update::ROUTE,
    providers::telesign::create::ROUTE,
    providers::telesign::update::ROUTE,
    providers::telnyx::create::ROUTE,
    providers::telnyx::update::ROUTE,
    providers::textmagic::create::ROUTE,
    providers::textmagic::update::ROUTE,
    providers::twilio::create::ROUTE,
    providers::twilio::update::ROUTE,
    providers::vonage::create::ROUTE,
    providers::vonage::update::ROUTE,
    providers::bird_sms::create::ROUTE,
    providers::bird_sms::update::ROUTE,
    providers::fcm::create::ROUTE,
    providers::fcm::update::ROUTE,
    providers::apns::create::ROUTE,
    providers::apns::update::ROUTE,
    providers::appwrite::create::ROUTE,
    providers::appwrite::update::ROUTE,
    providers::list::ROUTE,
    providers::get::ROUTE,
    providers::delete::ROUTE,
    // Topics
    topics::create::ROUTE,
    topics::list::ROUTE,
    topics::get::ROUTE,
    topics::update::ROUTE,
    topics::delete::ROUTE,
    // Subscribers
    topics::subscribers::create::ROUTE,
    topics::subscribers::list::ROUTE,
    topics::subscribers::get::ROUTE,
    topics::subscribers::delete::ROUTE,
    // Messages
    messages::list::ROUTE,
    messages::targets::list::ROUTE,
    messages::get::ROUTE,
];
