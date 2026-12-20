//! SDK inputs for Functions and Sites deployments.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub enum Field {
    TemplateText,
    RootDirectory,
    ReferenceType(&'static str, &'static [&'static str]),
    VcsReference,
    Activate,
    DownloadType,
    UploadFunctionId,
    Entrypoint,
    BuildSetting,
    Code,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::UploadFunctionId => {
                json!({"validator":"UID","default":"","nullable":true,"injections":["dbForProject"]})
            }
            Self::Entrypoint => json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":1028}),
            Self::BuildSetting => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":8192,"min":0})
            }
            Self::Code => json!({"validator":"File","default":[],"skipValidation":true}),
            Self::TemplateText => json!({"validator":"Text","default":"","min":0,"max":128}),
            Self::RootDirectory => json!({"validator":"Directory","default":"","max":128}),
            Self::ReferenceType(name, values) => json!({
                "validator":"WhiteList", "default":"", "values":values, "strict":false, "enum":{"name":name}
            }),
            Self::VcsReference => json!({"validator":"Text","default":"","max":255}),
            Self::DownloadType => json!({
                "validator":"WhiteList", "default":"source", "optional":true, "strict":false,
                "values":["source", "output"], "enum":{"name":"DeploymentDownloadType"}
            }),
            Self::Activate => json!({"validator":"Boolean","default":false,"optional":true,"loose":false}),
        }
    }
}
