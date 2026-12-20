//! PHP-served Project SDK operations in service order.
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use utopia_http::Method;

mod fields;

use crate::http::StaticQueries;
use fields::Field;

const GROUPS: &[Group] = &[Group::Api, Group::Project];

params! { spec Empty {

} }
params! { spec PageParams {
    param!("queries", Field::Page, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit and offset"),
    param!("total", Field::Total, "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec GetVariableParams {
    param!("variableId", Field::VariableId, "Variable unique ID."),
} }
params! { spec GetKeyParams {
    param!("keyId", Field::PlatformId, "Key ID."),
} }
params! { spec GetPlatformParams {
    param!("platformId", Field::PlatformId, "Platform ID."),
} }
params! { spec GetMockPhoneParams {
    param!("number", Field::NormalizedPhone, "Phone number associated with the mock phone. Must be a valid E.164 formatted phone number."),
} }
params! { spec GetVideoProfileParams {
    param!("profileId", Field::Uid, "Video profile unique ID."),
} }
params! { spec GetVideoProviderParams {
    param!("providerId", Field::Uid, "Video provider unique ID."),
} }

pub mod auth_methods;
pub mod delete;
pub mod get;
pub mod keys;
pub mod labels;
pub mod mock_phones;
pub mod oauth2;
pub mod passwords;
pub mod platforms;
pub mod policies;
pub mod prefs;
pub mod protocols;
pub mod services;
pub mod sessions;
pub mod smtp;
pub mod templates;
pub mod variables;
pub mod videos;

pub(crate) const ROUTES: &[Route] = &[
    delete::ROUTE,
    get::ROUTE,
    labels::update::ROUTE,
    protocols::update::ROUTE,
    services::update::ROUTE,
    prefs::get::ROUTE,
    prefs::update::ROUTE,
    sessions::delete::ROUTE,
    smtp::update::ROUTE,
    smtp::tests::create::ROUTE,
    templates::email::list::ROUTE,
    templates::email::get::ROUTE,
    templates::email::update::ROUTE,
    variables::create::ROUTE,
    variables::list::ROUTE,
    variables::get::ROUTE,
    variables::delete::ROUTE,
    variables::update::ROUTE,
    keys::create::ROUTE,
    keys::ephemeral::create::ROUTE,
    keys::list::ROUTE,
    keys::get::ROUTE,
    keys::delete::ROUTE,
    keys::update::ROUTE,
    passwords::delete::ROUTE,
    platforms::list::ROUTE,
    platforms::get::ROUTE,
    platforms::web::create::ROUTE,
    platforms::apple::create::ROUTE,
    platforms::android::create::ROUTE,
    platforms::windows::create::ROUTE,
    platforms::linux::create::ROUTE,
    platforms::web::update::ROUTE,
    platforms::apple::update::ROUTE,
    platforms::android::update::ROUTE,
    platforms::windows::update::ROUTE,
    platforms::linux::update::ROUTE,
    platforms::delete::ROUTE,
    mock_phones::create::ROUTE,
    mock_phones::list::ROUTE,
    mock_phones::get::ROUTE,
    mock_phones::update::ROUTE,
    mock_phones::delete::ROUTE,
    policies::list::ROUTE,
    policies::get::ROUTE,
    policies::membership_privacy::update::ROUTE,
    policies::mfa_factors::update::ROUTE,
    policies::passkey::update::ROUTE,
    policies::password_dictionary::update::ROUTE,
    policies::password_history::update::ROUTE,
    policies::password_strength::update::ROUTE,
    policies::password_personal_data::update::ROUTE,
    policies::password_pwned::update::ROUTE,
    policies::password_rotation::update::ROUTE,
    policies::session_alert::update::ROUTE,
    policies::session_duration::update::ROUTE,
    policies::session_invalidation::update::ROUTE,
    policies::session_limit::update::ROUTE,
    policies::user_limit::update::ROUTE,
    policies::deny_aliased_email::update::ROUTE,
    policies::deny_disposable_email::update::ROUTE,
    policies::deny_free_email::update::ROUTE,
    policies::deny_corporate_email::update::ROUTE,
    policies::deny_realtime_guests::update::ROUTE,
    policies::account_devices::update::ROUTE,
    videos::profiles::create::ROUTE,
    videos::profiles::list::ROUTE,
    videos::profiles::get::ROUTE,
    videos::profiles::update::ROUTE,
    videos::profiles::delete::ROUTE,
    videos::providers::widevine::create::ROUTE,
    videos::providers::widevine::update::ROUTE,
    videos::providers::playready::create::ROUTE,
    videos::providers::playready::update::ROUTE,
    videos::providers::fairplay::create::ROUTE,
    videos::providers::fairplay::update::ROUTE,
    videos::providers::clearkey::create::ROUTE,
    videos::providers::clearkey::update::ROUTE,
    videos::providers::list::ROUTE,
    videos::providers::get::ROUTE,
    videos::providers::delete::ROUTE,
    auth_methods::update::ROUTE,
    oauth2::list::ROUTE,
    oauth2::get::ROUTE,
    oauth2::github::update::ROUTE,
    oauth2::discord::update::ROUTE,
    oauth2::figma::update::ROUTE,
    oauth2::dropbox::update::ROUTE,
    oauth2::dailymotion::update::ROUTE,
    oauth2::bitbucket::update::ROUTE,
    oauth2::bitly::update::ROUTE,
    oauth2::r#box::update::ROUTE,
    oauth2::autodesk::update::ROUTE,
    oauth2::google::update::ROUTE,
    oauth2::zoom::update::ROUTE,
    oauth2::zoho::update::ROUTE,
    oauth2::yandex::update::ROUTE,
    oauth2::x::update::ROUTE,
    oauth2::wordpress::update::ROUTE,
    oauth2::webflow::update::ROUTE,
    oauth2::twitch::update::ROUTE,
    oauth2::stripe::update::ROUTE,
    oauth2::spotify::update::ROUTE,
    oauth2::slack::update::ROUTE,
    oauth2::podio::update::ROUTE,
    oauth2::notion::update::ROUTE,
    oauth2::salesforce::update::ROUTE,
    oauth2::yahoo::update::ROUTE,
    oauth2::linkedin::update::ROUTE,
    oauth2::disqus::update::ROUTE,
    oauth2::amazon::update::ROUTE,
    oauth2::etsy::update::ROUTE,
    oauth2::facebook::update::ROUTE,
    oauth2::tradeshift::update::ROUTE,
    oauth2::tradeshift_box::update::ROUTE,
    oauth2::paypal::update::ROUTE,
    oauth2::paypal_sandbox::update::ROUTE,
    oauth2::gitlab::update::ROUTE,
    oauth2::appwrite::update::ROUTE,
    oauth2::authentik::update::ROUTE,
    oauth2::auth0::update::ROUTE,
    oauth2::fusionauth::update::ROUTE,
    oauth2::keycloak::update::ROUTE,
    oauth2::oidc::update::ROUTE,
    oauth2::okta::update::ROUTE,
    oauth2::kick::update::ROUTE,
    oauth2::apple::update::ROUTE,
    oauth2::microsoft::update::ROUTE,
    oauth2::huggingface::update::ROUTE,
    oauth2::instagram::update::ROUTE,
    oauth2::patreon::update::ROUTE,
    oauth2::strava::update::ROUTE,
    oauth2::vk::update::ROUTE,
    oauth2::netlify::update::ROUTE,
    oauth2::clerk::update::ROUTE,
    oauth2::supabase::update::ROUTE,
    oauth2::railway::update::ROUTE,
    oauth2::reddit::update::ROUTE,
    oauth2::vercel::update::ROUTE,
    oauth2::atlassian::update::ROUTE,
    oauth2::line::update::ROUTE,
    oauth2::linear::update::ROUTE,
    oauth2::roblox::update::ROUTE,
    oauth2::workos::update::ROUTE,
    oauth2::resend::update::ROUTE,
    oauth2::bird::update::ROUTE,
    oauth2::tiktok::update::ROUTE,
    oauth2::kakao::update::ROUTE,
    oauth2::naver::update::ROUTE,
    oauth2::cloudflare::update::ROUTE,
    oauth2::vipps::update::ROUTE,
    oauth2::vipps_sandbox::update::ROUTE,
];
