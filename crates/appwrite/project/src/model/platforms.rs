//! Public fields of the Platform models. Their identifier is stored as `key`.
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::map_platform_type;
use appwrite_core::response::{Render, dt};
use appwrite_core::{Error, Result};
use serde::Serialize;
use serde_json::Value;
use utopia_database::Document;

/// Keep the stored document until its project has been checked.
pub(crate) struct PlatformRow(pub Document);

impl From<&Document> for PlatformRow {
    fn from(row: &Document) -> Self {
        Self(row.clone())
    }
}

impl PlatformRow {
    pub fn belongs_to(&self, project: &str) -> bool {
        !project.is_empty() && self.0.string("projectInternalId").as_deref() == Some(project)
    }
}

#[derive(Serialize)]
pub(crate) struct PlatformList {
    pub total: i64,
    pub platforms: Vec<Platform>,
}

#[derive(Serialize)]
pub(crate) struct Platform {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    name: String,
    r#type: String,
    #[serde(flatten)]
    details: Details,
}

#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum Details {
    Web {
        hostname: String,
        key: String,
    },
    Apple {
        bundle_identifier: String,
    },
    Android {
        application_id: String,
        fingerprints: Vec<String>,
        #[serde(flatten)]
        integrity: Integrity,
    },
    Windows {
        package_identifier_name: String,
    },
    Linux {
        package_name: String,
    },
    LegacyWeb {
        hostname: String,
        key: String,
        store: &'static str,
    },
    LegacyAndroid {
        fingerprints: Vec<String>,
        #[serde(flatten)]
        integrity: Integrity,
        key: String,
        store: &'static str,
        hostname: &'static str,
    },
    Legacy {
        key: String,
        store: &'static str,
        hostname: &'static str,
    },
}

/// Settings are shown. The service account stays on the server.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Integrity {
    integrity: String,
    google_project_number: String,
    device_integrity: String,
    allow_unrecognized_version: bool,
}

impl From<&Document> for Integrity {
    fn from(row: &Document) -> Self {
        let stored = row.json("integrity").unwrap_or_default();
        let text = |key: &str, default: &str| stored.get(key).and_then(Value::as_str).unwrap_or(default).to_owned();

        Self {
            integrity: text("provider", ""),
            google_project_number: text("googleProjectNumber", ""),
            device_integrity: text("deviceIntegrity", "none"),
            allow_unrecognized_version: stored
                .get("allowUnrecognizedVersion")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }
}

impl Details {
    /// `V21::parsePlatform()`: every identifier is `key` again, and `0` counts as empty.
    fn legacy(self) -> Self {
        let filled = |key: String| if key == "0" { String::new() } else { key };

        match self {
            Self::Web { hostname, key } => Self::LegacyWeb { hostname, key: filled(key), store: "" },
            Self::Android { application_id, fingerprints, integrity } => {
                Self::LegacyAndroid { fingerprints, integrity, key: filled(application_id), store: "", hostname: "" }
            }
            Self::Apple { bundle_identifier: key }
            | Self::Windows { package_identifier_name: key }
            | Self::Linux { package_name: key } => Self::Legacy { key: filled(key), store: "", hostname: "" },
            legacy => legacy,
        }
    }
}

impl Platform {
    /// A single platform of an unknown type is shown as a web platform.
    pub fn new(row: &Document, render: Render) -> Self {
        let kind = map_platform_type(&row.string_or_empty("type"));
        let key = row.string_or_empty("key");
        let details = match kind.as_str() {
            "apple" => Details::Apple { bundle_identifier: key },
            "android" => Details::Android {
                application_id: key,
                fingerprints: row.strings("fingerprints"),
                integrity: Integrity::from(row),
            },
            "windows" => Details::Windows { package_identifier_name: key },
            "linux" => Details::Linux { package_name: key },
            _ => Details::Web { hostname: row.string_or_empty("hostname"), key },
        };

        Self::with(row, kind, details, render)
    }

    /// The web routes answer with the web fields, whatever the stored type.
    pub fn web(row: &Document, render: Render) -> Self {
        let details = Details::Web { hostname: row.string_or_empty("hostname"), key: row.string_or_empty("key") };

        Self::with(row, map_platform_type(&row.string_or_empty("type")), details, render)
    }

    fn with(row: &Document, kind: String, details: Details, render: Render) -> Self {
        Self {
            id: row.id().to_owned(),
            created_at: dt(&row.datetime("$createdAt")),
            updated_at: dt(&row.datetime("$updatedAt")),
            name: row.string_or_empty("name"),
            r#type: kind,
            details: if render.before(1, 9, 0) { details.legacy() } else { details },
        }
    }

    /// A list has no model for an unknown type.
    pub fn listed(row: &Document, render: Render) -> Result<Self> {
        let platform = Self::new(row, render);
        if !matches!(platform.r#type.as_str(), "web" | "apple" | "android" | "windows" | "linux") {
            return Err(Error::internal(format!(
                "Missing model for rule: null (key: platforms, type: {})",
                platform.r#type
            )));
        }

        Ok(platform)
    }
}
