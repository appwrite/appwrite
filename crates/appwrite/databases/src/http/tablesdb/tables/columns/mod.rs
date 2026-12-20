pub mod bigint;
pub mod boolean;
pub mod datetime;
pub mod delete;
pub mod email;
pub mod r#enum;
pub mod float;
pub mod get;
pub mod integer;
pub mod ip;
pub mod line;
pub mod list;
pub mod longtext;
pub mod mediumtext;
pub mod point;
pub mod polygon;
pub mod relationship;
pub mod string;
pub mod text;
pub mod url;
pub mod varchar;

macro_rules! create_formatted_params {
    ($format:expr, $description:literal) => {
        use appwrite_core::platform::params::ProjectUid;
        use $crate::http::database_fields::Field;

        appwrite_core::params! { spec Params {
            appwrite_core::param!("databaseId", ProjectUid, "Database ID."),
            appwrite_core::param!("tableId", ProjectUid, "Table ID."),
            appwrite_core::param!("key", Field::ProjectKey, "Column Key."),
            appwrite_core::param!("required", Field::RequiredFlag, "Is column required?"),
            appwrite_core::param!("default", Field::FormattedDefault { format: $format, optional: true }, $description),
            appwrite_core::param!("array", Field::OptionalStrictFlag, "Is column an array?"),
            appwrite_core::param!("description", Field::Description, "Optional description for the column."),
        } }
    };
}

pub(super) use create_formatted_params;

macro_rules! update_formatted_params {
    ($format:expr, $description:literal) => {
        use appwrite_core::platform::params::ProjectUid;
        use $crate::http::database_fields::Field;

        appwrite_core::params! { spec Params {
            appwrite_core::param!("databaseId", ProjectUid, "Database ID."),
            appwrite_core::param!("tableId", ProjectUid, "Table ID."),
            appwrite_core::param!("key", Field::ProjectKey, "Column Key."),
            appwrite_core::param!("required", Field::RequiredFlag, "Is column required?"),
            appwrite_core::param!("default", Field::FormattedDefault { format: $format, optional: false }, $description),
            appwrite_core::param!("newKey", Field::NewKey, "New Column Key."),
            appwrite_core::param!("description", Field::UpdateDescription, "Optional description for the column."),
        } }
    };
}

pub(super) use update_formatted_params;
