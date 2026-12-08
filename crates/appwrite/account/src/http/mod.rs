//! HTTP actions, one file per route (`Modules/Account/Http`).

pub mod account;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Account
    account::get::ROUTE,
    account::prefs::get::ROUTE,
    account::delete::ROUTE,
    account::name::update::ROUTE,
    account::prefs::update::ROUTE,
    account::status::update::ROUTE,
    // Sessions
    account::sessions::list::ROUTE,
    account::sessions::get::ROUTE,
    account::sessions::bulk::delete::ROUTE,
    account::sessions::delete::ROUTE,
    account::sessions::update::ROUTE,
    account::jwts::create::ROUTE,
    // Identities and memberships
    account::identities::list::ROUTE,
    account::identities::delete::ROUTE,
    account::memberships::list::ROUTE,
    // MFA
    account::mfa::update::ROUTE,
    account::mfa::factors::list::ROUTE,
    account::mfa::recovery_codes::get::ROUTE,
    account::mfa::recovery_codes::create::ROUTE,
    account::mfa::recovery_codes::update::ROUTE,
    account::mfa::authenticators::delete::ROUTE,
    account::mfa::authenticators::create::ROUTE,
    account::mfa::authenticators::update::ROUTE,
    account::mfa::challenges::create::ROUTE,
    account::mfa::challenges::update::ROUTE,
    // Passkeys
    account::passkeys::list::ROUTE,
    account::passkeys::get::ROUTE,
    account::passkeys::update::ROUTE,
    account::passkeys::delete::ROUTE,
    // Devices
    account::devices::get::ROUTE,
    // Targets
    account::targets::push::create::ROUTE,
    account::targets::push::update::ROUTE,
    account::targets::push::delete::ROUTE,
    // Sign-up and sign-in
    account::create::ROUTE,
    account::sessions::anonymous::create::ROUTE,
    account::sessions::email::create::ROUTE,
    account::sessions::token::create::ROUTE,
    account::sessions::magic_url::update::ROUTE,
    account::sessions::phone::update::ROUTE,
    account::tokens::email::create::ROUTE,
    account::tokens::magic_url::create::ROUTE,
    account::tokens::phone::create::ROUTE,
    // OAuth2
    account::sessions::oauth2::get::ROUTE,
    account::tokens::oauth2::get::ROUTE,
    account::sessions::oauth2::callback::get::ROUTE,
    account::sessions::oauth2::callback::create::ROUTE,
    account::sessions::oauth2::redirect::ROUTE,
    account::email::update::ROUTE,
    account::password::update::ROUTE,
    account::phone::update::ROUTE,
    account::verifications::email::create::ROUTE,
    account::verifications::email::update::ROUTE,
    account::verifications::email::otp::create::ROUTE,
    account::verifications::email::otp::update::ROUTE,
    account::verifications::phone::create::ROUTE,
    account::verifications::phone::update::ROUTE,
    account::recovery::create::ROUTE,
    account::recovery::update::ROUTE,
    account::recovery::otp::create::ROUTE,
    account::recovery::otp::update::ROUTE,
];
