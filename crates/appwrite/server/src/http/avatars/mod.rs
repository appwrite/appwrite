//! PHP-served Avatars SDK operations in service order.
use appwrite_core::platform::params::{Bool, Parameter, RequiredText, SdkOptions, Text, Uid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

const GROUPS: &[Group] = &[Group::Api, Group::Avatars];
const TEAM: &[Group] = &[Group::Api, Group::Avatars, Group::Teams];
const AUTH: &[&str] = &["Admin", "Session", "Key", "JWT"];
const LOCATION_AUTH: SdkOptions = SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]);
const REMOTE_IMAGE: Labels = Labels { abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 60, 60)], ..Labels::NONE };
const SCREENSHOT: Labels = Labels { abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 60, 3600)], ..Labels::NONE };
const PHOTO_WRITE: Labels =
    Labels { abuse: &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId], 60, 60)], ..Labels::NONE };

enum Field {
    Dimension(u16),
    CreditCard,
    Quality,
    Browser,
    Flag,
    Url,
    Size,
    Margin,
    Background,
    ScreenshotUrl,
    Headers,
    ViewportWidth,
    ViewportHeight,
    Scale,
    Theme,
    UserAgent,
    BrowserFlag,
    Locale,
    Timezone,
    Latitude,
    Longitude,
    Accuracy,
    Permissions,
    Sleep,
    Width,
    Height,
    ScreenshotQuality,
    ImageFormat,
    PhotoQuality,
    Output,
    Rating,
    PhotoUserId,
    EmailHash,
    Name,
    File,
    UserId,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Dimension(size) => json!({"default":size,"validator":"Range","optional":true,"min":0,"max":2000}),
            Self::CreditCard => json!({"default":"","validator":"AvatarCode","enum":{"name":"CreditCard"}}),
            Self::Quality => json!({"default":-1,"validator":"Range","optional":true,"min":-1,"max":100}),
            Self::Browser => json!({"default":"","validator":"AvatarCode","enum":{"name":"Browser"}}),
            Self::Flag => json!({"default":"","validator":"AvatarCode","enum":{"name":"Flag"}}),
            Self::Url => json!({"default":"","validator":"InjectedPublicURL","injections":["publicURL"]}),
            Self::Size => json!({"default":400,"validator":"Range","optional":true,"min":1,"max":1000}),
            Self::Margin => json!({"default":1,"validator":"Range","optional":true,"min":0,"max":10}),
            Self::Background => json!({"default":"","validator":"HexColor","optional":true}),
            Self::ScreenshotUrl => {
                json!({"default":"","validator":"InjectedPublicURL","injections":["publicURL"],"example":"https://example.com"})
            }
            Self::Headers => {
                json!({"default":[],"validator":"Assoc","optional":true,"example":"{\"Accept-Language\":\"en-US,en;q=0.9\"}"})
            }
            Self::ViewportWidth => {
                json!({"default":1280,"validator":"Range","optional":true,"example":"1920","min":1,"max":1920})
            }
            Self::ViewportHeight => {
                json!({"default":720,"validator":"Range","optional":true,"example":"1080","min":1,"max":1080})
            }
            Self::Scale => {
                json!({"default":1,"validator":"FloatRange","optional":true,"example":"2","min":0.1,"max":3})
            }
            Self::Theme => {
                json!({"default":"light","validator":"WhiteList","optional":true,"example":"dark","enum":{"name":"BrowserTheme"},"values":["light","dark"],"strict":false})
            }
            Self::UserAgent => {
                json!({"default":"","validator":"Text","optional":true,"example":"Mozilla/5.0 (iPhone; CPU iPhone OS 14_0 like Mac OS X) AppleWebKit/605.1.15","max":512})
            }
            Self::BrowserFlag => json!({"default":false,"validator":"Boolean","optional":true,"example":"true"}),
            Self::Locale => json!({"default":"","validator":"Text","optional":true,"example":"en-US","max":10}),
            Self::Timezone => {
                json!({"default":"","validator":"Timezone","optional":true,"example":"America/New_York","enum":{"name":"Timezone"}})
            }
            Self::Latitude => {
                json!({"default":0,"validator":"FloatRange","optional":true,"example":"37.7749","min":-90,"max":90})
            }
            Self::Longitude => {
                json!({"default":0,"validator":"FloatRange","optional":true,"example":"-122.4194","min":-180,"max":180})
            }
            Self::Accuracy => {
                json!({"default":0,"validator":"FloatRange","optional":true,"example":"100","min":0,"max":100000})
            }
            Self::Permissions => {
                json!({"default":[],"validator":"WhiteList","optional":true,"example":"[\"geolocation\",\"notifications\"]","enum":{"name":"BrowserPermission"},"arrayMax":0,"strict":false,"values":["geolocation","camera","microphone","notifications","midi","push","clipboard-read","clipboard-write","payment-handler","usb","bluetooth","accelerometer","gyroscope","magnetometer","ambient-light-sensor","background-sync","persistent-storage","screen-wake-lock","web-share","xr-spatial-tracking"]})
            }
            Self::Sleep => json!({"default":0,"validator":"Range","optional":true,"example":"3","min":0,"max":10}),
            Self::Width => json!({"default":0,"validator":"Range","optional":true,"example":"800","min":0,"max":2000}),
            Self::Height => json!({"default":0,"validator":"Range","optional":true,"example":"600","min":0,"max":2000}),
            Self::ScreenshotQuality => {
                json!({"default":-1,"validator":"Range","optional":true,"example":"85","min":-1,"max":100})
            }
            Self::ImageFormat => {
                json!({"default":"","validator":"ImageFormat","optional":true,"example":"jpeg","enum":{"name":"ImageFormat"}})
            }
            Self::PhotoQuality => json!({"default":100,"validator":"Range","optional":true,"min":0,"max":100}),
            Self::Output => {
                json!({"default":"png","validator":"WhiteList","optional":true,"values":["png","jpg","webp"],"strict":true})
            }
            Self::Rating => {
                json!({"default":"g","validator":"WhiteList","optional":true,"values":["g","pg","r","x"],"strict":true})
            }
            Self::PhotoUserId => {
                json!({"default":"","validator":"PhotoUserId","optional":true,"injections":["dbForProject"],"example":"current()"})
            }
            Self::EmailHash => {
                json!({"default":"","validator":"Text","optional":true,"max":64,"min":64,"alphabet":"hex"})
            }
            Self::Name => json!({"default":"","validator":"Text","optional":true,"max":128,"min":0}),
            Self::File => json!({"default":[],"validator":"File","skipValidation":true}),
            Self::UserId => json!({"default":"","validator":"UID","optional":true,"injections":["dbForProject"]}),
        }
    }
}

pub mod browsers;
pub mod credit_cards;
pub mod favicon;
pub mod flags;
pub mod image;
pub mod initials;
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
