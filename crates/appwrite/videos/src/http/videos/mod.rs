//! The routes under `/v1/videos`, in the order the SDK specs list them.

use http::StatusCode;
use serde_json::{Value as Json, json};
use utopia_database::validator::permissions::Permissions;
use utopia_database::{Database, Document, Kind, Permission, PermissionType, Query, Value};
use utopia_http::{Method, Response};
use utopia_validators::object::{self, Nullable, Range, Type, Validator, Verdict, WhiteList};
use utopia_video::System;

use appwrite_core::database::collections;
use appwrite_core::database::documents::{Attributes, is_text, sequence_text};
use appwrite_core::platform::params::{
    Bool, CustomId, Input, OptionalUid, Parameter, QueryList, SdkOptions, StaticQueryList, Text, Uid,
};
use appwrite_core::platform::{ActionContext, Audit, Context, Labels, Limit, Part, Route};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{Error, ErrorType, Result, params, route};

use crate::jobs::{self, Job};
use crate::{
    AUTH, GROUPS, LABELS, READ, VIDEO, VIDEOS, WRITE, access, codec, listing, model, playback, protection, status,
};

const LOCATION_AUTH: SdkOptions = SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]);

/// [`VIDEO`] of a licence route. A device asks once per playback and again when its licence runs
/// out, so a caller is held to 60 requests a minute for one video: a licence is the one request
/// that costs the project's provider something.
const LICENSE: Labels = Labels {
    abuse: &[Limit::attempts(&[Part::ProjectId, Part::Ip, Part::Url, Part::Param("videoId")], 60, 60)],
    ..VIDEO
};

/// A caption's name goes into quoted and line-delimited manifests, so the characters that
/// structure one are refused at the door.
fn caption_name() -> object::Text {
    let letters = object::Text::ALPHABET_UPPER.into_iter().chain(object::Text::ALPHABET_LOWER);
    let allowed = letters.chain(object::Text::NUMBERS).chain([" ", "-", ".", ",", "(", ")", "_", "'"]);
    object::Text::new(128).with_allow_list(allowed)
}

struct CaptionName;

impl Input for CaptionName {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &caption_name())
    }
}

impl Parameter for CaptionName {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"Text","max":128,"alphabet":"caption","optional":false})
    }
}

struct OptionalCaptionName;

impl Input for OptionalCaptionName {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &caption_name())?.unwrap_or_default())
    }
}

impl Parameter for OptionalCaptionName {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"Text","max":128,"alphabet":"caption","optional":true})
    }
}

/// The ISO 639-2 codes of `locale-languages`, in any case.
fn languages(context: &mut Context) -> Result<WhiteList> {
    let context = ActionContext::new(context);
    let Some(languages) = context.locale_languages() else {
        return Err(Error::internal("The languages could not be read."));
    };
    Ok(WhiteList::new(&languages.iter().map(|language| language.code2()).collect::<Vec<_>>()))
}

struct Language;

impl Input for Language {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let languages = languages(context)?;
        context.required_str(name, &languages)
    }
}

impl Parameter for Language {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"CaptionLanguage","optional":false})
    }
}

struct OptionalLanguage;

impl Input for OptionalLanguage {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let languages = languages(context)?;
        Ok(context.optional_str(name, "", &languages)?.unwrap_or_default())
    }
}

impl Parameter for OptionalLanguage {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"CaptionLanguage","optional":true})
    }
}

struct NullableName;

impl Input for NullableName {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        match context.optional(name, Json::Null, &Nullable(object::Text::new(2048)))? {
            Json::String(name) => Ok(Some(name)),
            _ => Ok(None),
        }
    }
}

impl Parameter for NullableName {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"Text","max":2048,"nullable":true,"optional":true})
    }
}

struct NullableBool;

impl Input for NullableBool {
    type Output = Option<bool>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Option<bool>> {
        Ok(context.optional(name, Json::Null, &Nullable(object::Boolean::STRICT))?.as_bool())
    }
}

impl Parameter for NullableBool {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"Boolean","nullable":true,"optional":true,"loose":false})
    }
}

/// `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [read, update, delete, write])` on a param.
struct PermissionList(Permissions);

impl Validator for PermissionList {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Json) -> bool {
        self.0.is_valid(&Value::from_json(value))
    }

    fn validate(&self, value: object::Input<'_>) -> std::result::Result<Verdict, object::Error> {
        Ok(Verdict::of(match value {
            object::Input::Json(value) => self.is_valid(value),
            object::Input::Value(value) => value.try_to_json().is_some_and(|value| self.is_valid(&value)),
        }))
    }

    fn is_array(&self) -> bool {
        true
    }

    fn kind(&self) -> Type {
        Type::Array
    }
}

struct VideoPermissions;

impl Input for VideoPermissions {
    type Output = Option<Vec<String>>;

    /// `Permission::aggregate()` of the permissions sent, which must be for roles the caller
    /// holds ([`access::check_roles`]).
    fn read(&self, context: &mut Context, name: &str) -> Result<Option<Vec<String>>> {
        const ALLOWED: [PermissionType; 4] =
            [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write];
        let validator = PermissionList(Permissions::new(LIMIT_ARRAY_PARAMS_SIZE as i64, &ALLOWED));
        let Json::Array(items) = context.optional(name, Json::Null, &Nullable(validator))? else { return Ok(None) };
        let permissions: Vec<String> = items.iter().filter_map(Json::as_str).map(str::to_owned).collect();
        Ok(Some(Permission::aggregate(&permissions, &access::PERMISSIONS)?))
    }
}

impl Parameter for VideoPermissions {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"Permissions","nullable":true,"optional":true,"max":LIMIT_ARRAY_PARAMS_SIZE,"allowed":["read","update","delete","write"]})
    }
}

struct StreamIndex;

impl Input for StreamIndex {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        Ok(integer(&context.required(name, &Range::new(0, 10))?))
    }
}

impl Parameter for StreamIndex {
    fn metadata(&self) -> Json {
        json!({"default":0,"validator":"Range","min":0,"max":10})
    }
}

struct Dimension;

impl Input for Dimension {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        Ok(integer(&context.optional(name, Json::from(0), &Range::new(0, 4000))?))
    }
}

impl Parameter for Dimension {
    fn metadata(&self) -> Json {
        json!({"default":0,"validator":"Range","min":0,"max":4000,"optional":true})
    }
}

/// A validated integer.
fn integer(value: &Json) -> i64 {
    Range::value(value).unwrap_or_else(|| php_std::format::Arg::from(value).to_int())
}

struct ThumbnailFormat;

impl Input for ThumbnailFormat {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let formats: Vec<&str> = appwrite_storage::OUTPUTS.iter().map(|(name, ..)| *name).collect();
        Ok(context.optional_str(name, "", &WhiteList::strict(&formats))?.unwrap_or_default())
    }
}

impl Parameter for ThumbnailFormat {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"ThumbnailFormat","optional":true,"enum":{"name":"ImageFormat"}})
    }
}

struct Output;

impl Input for Output {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::strict(codec::OUTPUTS))
    }
}

impl Parameter for Output {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"WhiteList","values":codec::OUTPUTS,"strict":true,"enum":{"name":"VideoOutput"}})
    }
}

/// How a video is protected, `none` when the request does not say.
struct ProtectionChoice;

impl Input for ProtectionChoice {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let choice = context.optional_str(name, protection::NONE, &WhiteList::strict(protection::PROTECTIONS))?;
        Ok(choice.unwrap_or_else(|| protection::NONE.to_owned()))
    }
}

impl Parameter for ProtectionChoice {
    fn metadata(&self) -> Json {
        json!({"default":protection::NONE,"validator":"WhiteList","values":protection::PROTECTIONS,"strict":true,"optional":true,"enum":{"name":"VideoProtection"}})
    }
}

/// How a video is to be protected from now on, nothing when the request leaves it as it is.
struct NullableProtection;

impl Input for NullableProtection {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        let validator = Nullable(WhiteList::strict(protection::PROTECTIONS));
        Ok(context.optional(name, Json::Null, &validator)?.as_str().map(str::to_owned))
    }
}

impl Parameter for NullableProtection {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"WhiteList","values":protection::PROTECTIONS,"strict":true,"nullable":true,"optional":true,"enum":{"name":"VideoProtection"}})
    }
}

/// `$segmentCache->purge()`: drops the public copies of the video's segments, whose addresses a
/// write to its children does not change.
async fn purge_segments(context: &Context, video: &Document) -> Result<()> {
    context.state.hooks.purge_video_segments(&context.project.id, video.id()).await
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
