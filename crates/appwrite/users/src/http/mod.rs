//! HTTP actions, one file per route (`Modules/Users/Http`).

pub mod users;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Users
    users::create::ROUTE,
    users::argon2::create::ROUTE,
    users::bcrypt::create::ROUTE,
    users::md5::create::ROUTE,
    users::sha::create::ROUTE,
    users::phpass::create::ROUTE,
    users::scrypt::create::ROUTE,
    users::scrypt::modified::create::ROUTE,
    users::list::ROUTE,
    users::get::ROUTE,
    users::delete::ROUTE,
    // Attributes
    users::status::update::ROUTE,
    users::labels::update::ROUTE,
    users::impersonator::update::ROUTE,
    users::name::update::ROUTE,
    users::password::update::ROUTE,
    users::password::delete::ROUTE,
    users::email::update::ROUTE,
    users::phone::update::ROUTE,
    users::verification::update::ROUTE,
    users::verification::phone::update::ROUTE,
    users::mfa::update::ROUTE,
    // Preferences
    users::prefs::get::ROUTE,
    users::prefs::update::ROUTE,
    // Targets
    users::targets::create::ROUTE,
    users::targets::list::ROUTE,
    users::targets::get::ROUTE,
    users::targets::update::ROUTE,
    users::targets::delete::ROUTE,
    // Sessions, tokens, JWTs
    users::sessions::create::ROUTE,
    users::sessions::list::ROUTE,
    users::sessions::delete::ROUTE,
    users::sessions::bulk::delete::ROUTE,
    users::tokens::create::ROUTE,
    users::jwts::create::ROUTE,
    // Memberships and identities
    users::memberships::list::ROUTE,
    users::identities::list::ROUTE,
    users::identities::delete::ROUTE,
    // MFA
    users::mfa::factors::list::ROUTE,
    users::mfa::challenges::get::ROUTE,
    users::mfa::recovery_codes::get::ROUTE,
    users::mfa::recovery_codes::create::ROUTE,
    users::mfa::recovery_codes::update::ROUTE,
    users::mfa::authenticators::delete::ROUTE,
    // Passkeys
    users::passkeys::list::ROUTE,
    users::passkeys::get::ROUTE,
    users::passkeys::update::ROUTE,
    users::passkeys::delete::ROUTE,
];
