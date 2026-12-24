//! `Attributes/{Point,Line,Polygon}/{Create,Update}.php`.

use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::adapter::Feature;
use utopia_database::capability::Capability;
use utopia_database::{Database, Value};
use utopia_http::Response;

use super::columns::{Change, Column, add, change};
use super::definitions::Owner;
use crate::Api;

#[derive(Clone, Copy)]
pub(in crate::http) enum Kind {
    Point,
    Line,
    Polygon,
}

impl Kind {
    /// The column's type.
    pub fn name(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Line => "linestring",
            Self::Polygon => "polygon",
        }
    }

    /// The parameter's type in the API's specification.
    pub fn validator(self) -> &'static str {
        match self {
            Self::Point => "Point",
            Self::Line => "Line",
            Self::Polygon => "Polygon",
        }
    }
}

pub(in crate::http) struct New {
    pub key: String,
    pub required: bool,
    pub default: Value,
    pub description: String,
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    kind: Kind,
    new: New,
) -> Result<Response> {
    check_supported(&context.db()?)?;
    let New { key, required, default, description } = new;
    let column = Column {
        key,
        kind: kind.name(),
        size: 0,
        required,
        default,
        array: false,
        format: None,
        filters: Vec::new(),
        description,
    };
    add(context, api, database_id, group, column).await
}

pub(in crate::http) struct Changes {
    pub required: bool,
    pub default: Value,
    pub new_key: Option<String>,
    pub description: Option<String>,
}

pub(in crate::http) async fn update(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
    kind: Kind,
    changes: Changes,
) -> Result<Response> {
    check_supported(&context.db()?)?;
    let Changes { required, default, new_key, description } = changes;
    let changed = Change {
        kind: kind.name(),
        format: "",
        elements: None,
        size: None,
        required,
        default,
        min: None,
        max: None,
        new_key,
        description,
    };
    change(context, api, database_id, group, key, changed).await
}

fn check_supported(database: &Database) -> Result<()> {
    if database.adapter().has_feature(Feature::Spatial) {
        return Ok(());
    }
    let message = "Spatial columns are not supported by this database.";
    Err(Error::with_message(ErrorType::GeneralFeatureUnsupported, message))
}

/// Refuses a required column over existing rows where the database can't leave theirs empty.
pub(super) async fn check_empty(api: Api, data: &Database, owner: Owner<'_>) -> Result<()> {
    if data.profile().supports(Capability::IndexSpatialNull) {
        return Ok(());
    }
    if data.authorization().skip(data.count(&owner.table(), Vec::new(), None)).await? == 0 {
        return Ok(());
    }
    let message = "Failed to add required spatial column: existing rows present. Make the column optional.";
    Err(Error::with_message(api.structure_invalid(), message))
}
