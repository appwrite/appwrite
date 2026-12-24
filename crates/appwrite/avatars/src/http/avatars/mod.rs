//! Avatars SDK operations in service order.
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};

use crate::http::LOCATION_AUTH;

const GROUPS: &[Group] = &[Group::Api, Group::Avatars];
const TEAM: &[Group] = &[Group::Api, Group::Avatars, Group::Teams];
const AUTH: &[&str] = &["Admin", "Session", "Key", "JWT"];

/// `APP_LIMIT_WRITE_RATE_DEFAULT` in `APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT`.
const WRITES: &[Limit] = &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId], 60, 60)];
/// Each request makes Appwrite fetch a URL.
const FETCHES: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 60, 60)];

/// Clients keep an image for 30 days, and one drawn from the parameters alone for 45.
pub(crate) const CACHE_CONTROL: &str = "private, max-age=2592000";
const DRAWN_CACHE_CONTROL: &str = "private, max-age=3888000";
/// A photo can change at any time.
const PHOTO_CACHE_CONTROL: &str = "private, no-store";

/// A user photo's write. `usage.resource` is the caller, whose photo it may not be.
const USER_PHOTO: Labels = Labels { abuse: WRITES, usage_resource: "user/{user.$id}", ..Labels::NONE };
/// Team photos belong to Teams too, so the project's Teams switch still covers them.
const TEAM_PHOTO: Labels = Labels { services: &["teams"], ..Labels::NONE };

pub mod browsers;
pub mod credit_cards;
pub mod favicon;
pub mod flags;
pub mod image;
pub mod initials;
pub(crate) mod inputs;
pub mod photo;
pub mod qr;
pub mod screenshots;
pub mod teams;

pub(crate) const ROUTES: &[Route] = &[
    credit_cards::get::ROUTE,
    browsers::get::ROUTE,
    flags::get::ROUTE,
    image::get::ROUTE,
    favicon::get::ROUTE,
    qr::get::ROUTE,
    initials::get::ROUTE,
    screenshots::get::ROUTE,
    photo::get::ROUTE,
    photo::update::ROUTE,
    photo::delete::ROUTE,
    teams::photo::get::ROUTE,
    teams::photo::update::ROUTE,
    teams::photo::delete::ROUTE,
];
