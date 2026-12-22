use crate::http::presences::*;

params! { spec Params {
    param!("presenceId", ProjectUid, "Presence unique ID."),
    param!("userId", Field::User, "User ID."),
    param!("status", Field::NewStatus, "Presence status."),
    param!("expiresAt", Field::Expiry, "Presence expiry datetime."),
    param!("metadata", Field::NewMetadata, "Presence metadata object."),
    param!("permissions", Field::Permissions, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("purge", Bool(false), "When true, purge cached responses used by list presences endpoint."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/presences/:presenceId",
    namespace: "presences", name: "updatePresence", sdk: "update",
    scopes: &["presences.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update presence",
    description: "/docs/references/presences/update.md",
    group: "presences", auth: &["Session", "Admin"],
    params: Params, responses: &[ok!("presence")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: None,
        parameters: &[Required("presenceId"), Optional("status"), Optional("expiresAt"), Optional("metadata"), Optional("permissions"), Optional("purge")],
        additional: &[SdkMethod {
            deprecated: None,
            name: "update",
            summary: "Update presence",
            description: "/docs/references/presences/update.md",
            auth: &["Key", "JWT"],
            parameters: &[Required("presenceId"), Required("userId"), Optional("status"), Optional("expiresAt"), Optional("metadata"), Optional("permissions"), Optional("purge")],
            responses: &[ok!("presence")],
        }],
    },
    serve: Php,
);
