//! SDK inputs shared by template and VCS deployments.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub enum Field {
    TemplateText,
    RootDirectory,
    ReferenceType(&'static str, &'static [&'static str]),
    VcsReference,
    Activate,
    DownloadType,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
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
