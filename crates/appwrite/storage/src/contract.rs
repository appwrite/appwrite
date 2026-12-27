//! SDK fields for Storage. HTTP actions keep their own request parsing.
use appwrite_core::platform::params::{Contract, Field as ParameterField, Parameter, SdkOptions};
use serde_json::{Value, json};

pub const LOCATION: SdkOptions = SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]);

pub const fn buckets(
    summary: &'static str,
    description: &'static str,
    params: &'static [ParameterField],
    responses: &'static [(u16, &'static str)],
) -> Contract {
    Contract {
        summary,
        description,
        params,
        responses,
        group: Some("buckets"),
        auth: &["Admin", "Key"],
        options: SdkOptions::Default,
        public: true,
        request_examples: None,
        sdk_aliases: None,
        sdk_current: None,
        preview_only: false,
        preview_only_platforms: &[],
        method_type: None,
        content_type: None,
    }
}

pub const fn files(
    summary: &'static str,
    description: &'static str,
    params: &'static [ParameterField],
    responses: &'static [(u16, &'static str)],
) -> Contract {
    Contract {
        group: Some("files"),
        auth: &["Admin", "Session", "Key", "JWT"],
        ..buckets(summary, description, params, responses)
    }
}

pub enum Field {
    Name { update: bool },
    Description { update: bool },
    BucketPermissions,
    FilePermissions,
    LooseBoolean,
    FileSize { update: bool },
    Extensions { update: bool },
    Compression { update: bool },
    File,
    Filename,
    Folder,
    Range(i64, i64, i64),
    Gravity,
    HexColor,
    Opacity,
    Output,
}

// Bytes::human($limit, 0) promotes a rounded 1000 to the next decimal unit.
fn human(limit: i64) -> String {
    let mut value = limit as f64;
    let mut unit = "B";
    for next in ["kB", "MB", "GB", "TB", "PB", "EB"] {
        if value.abs().round() < 1000.0 {
            break;
        }
        value /= 1000.0;
        unit = next;
    }
    format!("{value:.0}{unit}")
}

impl Parameter for Field {
    fn description(&self, text: &str) -> String {
        if matches!(self, Self::FileSize { .. }) {
            let limit = utopia_system::env("_APP_STORAGE_LIMIT").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            return text.replace("{storageLimit}", &human(limit));
        }
        text.to_owned()
    }

    fn metadata(&self) -> Value {
        match *self {
            Self::Name { update } => json!({"validator":"Text","max":128,"default": (!update).then_some("")}),
            Self::Description { update } => {
                json!({"validator":"Text","max":1024,"min":0,"default": (!update).then_some(""),"optional":true,"nullable":update})
            }
            Self::BucketPermissions | Self::FilePermissions => {
                let mut allowed = vec!["read", "update", "delete", "write"];
                if matches!(self, Self::BucketPermissions) {
                    allowed.push("create");
                }
                json!({"validator":"Permissions","allowed":allowed,"max":100,"optional":true,"nullable":true,"default":null})
            }
            Self::LooseBoolean => json!({"validator":"Boolean","optional":true,"nullable":true,"default":null}),
            Self::FileSize { update } => {
                json!({"validator":"FileSize","injections":["plan"],"min":0,"default":(!update).then(||json!({})),"nullable":update,"optional":true})
            }
            Self::Extensions { update } => {
                json!({"validator":"Extensions","default":(!update).then(||json!([])),"nullable":update,"optional":true})
            }
            Self::Compression { update } => {
                json!({"validator":"WhiteList","values":["none","gzip","zstd"],"default":(!update).then_some("none"),"enum":{"name":"Compression"},"nullable":update,"optional":true})
            }
            Self::File => json!({"validator":"File","default":[],"skipValidation":true}),
            Self::Filename => json!({"validator":"Filename","optional":true,"default":null}),
            Self::Folder => json!({"validator":"Folder","optional":true,"default":""}),
            Self::Range(min, max, default) => {
                json!({"validator":"Range","min":min,"max":max,"optional":true,"default":default})
            }
            Self::Gravity => {
                json!({"validator":"WhiteList","values":["auto","center","top-left","top","top-right","left","right","bottom-left","bottom","bottom-right"],"strict":false,"enum":{"name":"ImageGravity"},"optional":true,"default":"center"})
            }
            Self::HexColor => json!({"validator":"HexColor","optional":true,"default":""}),
            Self::Opacity => json!({"validator":"FloatRange","min":0,"max":1,"optional":true,"default":1}),
            Self::Output => {
                json!({"validator":"ImageFormat","optional":true,"default":"","enum":{"name":"ImageFormat"}})
            }
        }
    }
}
