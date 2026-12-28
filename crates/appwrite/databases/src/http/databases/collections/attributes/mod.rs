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
        use appwrite_core::Result;
        use appwrite_core::platform::ActionContext;
        use appwrite_core::platform::params::ProjectUid;
        use utopia_http::Response;
        use $crate::Api;
        use $crate::http::database_fields::{Description, FormattedDefault, Required, StrictFlag};
        use $crate::http::schema::AttributeKey;
        use $crate::http::schema::formats::{New, create};

        appwrite_core::params! { Params {
            database_id: param!("databaseId", ProjectUid, "Database ID."),
            collection_id: param!("collectionId", ProjectUid, "Collection ID."),
            key: param!("key", AttributeKey, "Attribute Key."),
            required: param!("required", Required, "Is attribute required?"),
            default: param!("default", FormattedDefault($format, true), $description),
            array: param!("array", StrictFlag, "Is attribute an array?"),
            description: param!("description", Description, "Optional description for the attribute."),
        } }

        pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
            let Params { database_id, collection_id, key, required, default, array, description } = params;
            let new = New { key, required, default, array, description };
            create(context, Api::Collections, &database_id, &collection_id, $format, new).await
        }
    };
}

pub(super) use create_formatted_params;

macro_rules! update_formatted_params {
    ($format:expr, $description:literal) => {
        use appwrite_core::Result;
        use appwrite_core::platform::ActionContext;
        use appwrite_core::platform::params::ProjectUid;
        use utopia_http::Response;
        use $crate::Api;
        use $crate::http::database_fields::{FormattedDefault, Required, UpdateDescription};
        use $crate::http::schema::formats::{Changes, update};
        use $crate::http::schema::{AttributeKey, NewKey};

        appwrite_core::params! { Params {
            database_id: param!("databaseId", ProjectUid, "Database ID."),
            collection_id: param!("collectionId", ProjectUid, "Collection ID."),
            key: param!("key", AttributeKey, "Attribute Key."),
            required: param!("required", Required, "Is attribute required?"),
            default: param!("default", FormattedDefault($format, false), $description),
            new_key: param!("newKey", NewKey, "New Attribute Key."),
            description: param!("description", UpdateDescription, "Optional description for the attribute."),
        } }

        pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
            let Params { database_id, collection_id, key, required, default, new_key, description } = params;
            let changes = Changes { required, default, new_key, description };
            update(context, Api::Collections, &database_id, &collection_id, &key, $format, changes).await
        }
    };
}

pub(super) use update_formatted_params;
