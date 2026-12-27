//! Video SDK declarations in PHP service order.
use appwrite_core::platform::params::{Bool, CustomId, OptionalUid, Parameter, Text, Uid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::{LOCATION_AUTH, StaticQueries};

const GROUPS: &[Group] = &[Group::Api, Group::Videos];
const AUTH: &[&str] = &["Admin", "Session", "Key", "JWT"];
/// A licence request counts against the video it unlocks.
const LICENSE: Labels = Labels {
    abuse: &[Limit::attempts(&[Part::ProjectId, Part::Ip, Part::Url, Part::Param("videoId")], 60, 60)],
    ..Labels::NONE
};

enum Field {
    CaptionName(bool),
    Language(bool),
    UpdateName,
    UpdateDefault,
    Permissions,
    StreamIndex,
    Dimension,
    ThumbnailFormat,
    Output,
    Protection,
    UpdateProtection,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::CaptionName(optional) => {
                json!({"default":"","validator":"Text","max":128,"alphabet":"caption","optional":optional})
            }
            Self::Language(optional) => json!({"default":"","validator":"CaptionLanguage","optional":optional}),
            Self::UpdateName => json!({"default":null,"validator":"Text","max":2048,"nullable":true,"optional":true}),
            Self::UpdateDefault => {
                json!({"default":null,"validator":"Boolean","nullable":true,"optional":true,"loose":false})
            }
            Self::Permissions => {
                json!({"default":null,"validator":"Permissions","nullable":true,"optional":true,"max":LIMIT_ARRAY_PARAMS_SIZE,"allowed":["read","update","delete","write"]})
            }
            Self::StreamIndex => json!({"default":0,"validator":"Range","min":0,"max":10}),
            Self::Dimension => json!({"default":0,"validator":"Range","min":0,"max":4000,"optional":true}),
            Self::ThumbnailFormat => {
                json!({"default":"","validator":"ThumbnailFormat","optional":true,"enum":{"name":"ImageFormat"}})
            }
            Self::Output => {
                json!({"default":"","validator":"WhiteList","values":["hls","dash","cmaf"],"strict":true,"enum":{"name":"VideoOutput"}})
            }
            Self::Protection => {
                json!({"default":"none","validator":"WhiteList","values":["none","drm"],"strict":true,"optional":true,"enum":{"name":"VideoProtection"}})
            }
            Self::UpdateProtection => {
                json!({"default":null,"validator":"WhiteList","values":["none","drm"],"strict":true,"nullable":true,"optional":true,"enum":{"name":"VideoProtection"}})
            }
        }
    }
}

pub mod captions;
pub mod codecs;
pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod outputs;
pub mod renditions;
pub mod thumbnails;
pub mod timelines;
pub mod update;

pub(crate) const ROUTES: &[Route] = &[
    create::ROUTE,
    get::ROUTE,
    list::ROUTE,
    update::ROUTE,
    delete::ROUTE,
    timelines::get::ROUTE,
    thumbnails::get::ROUTE,
    captions::create::ROUTE,
    captions::list::ROUTE,
    captions::update::ROUTE,
    captions::delete::ROUTE,
    renditions::create::ROUTE,
    renditions::get::ROUTE,
    renditions::list::ROUTE,
    renditions::delete::ROUTE,
    outputs::hls::manifest::get::ROUTE,
    outputs::dash::manifest::get::ROUTE,
    outputs::cmaf::hls::manifest::get::ROUTE,
    outputs::cmaf::dash::manifest::get::ROUTE,
    outputs::renditions::streams::manifest::get::ROUTE,
    outputs::cmaf::renditions::streams::manifest::get::ROUTE,
    outputs::renditions::segments::get::ROUTE,
    outputs::captions::manifest::get::ROUTE,
    outputs::captions::segments::get::ROUTE,
    outputs::licenses::widevine::create::ROUTE,
    outputs::licenses::playready::create::ROUTE,
    outputs::licenses::fairplay::create::ROUTE,
    outputs::licenses::fairplay::certificate::get::ROUTE,
    outputs::licenses::clearkey::create::ROUTE,
    codecs::list::ROUTE,
];
