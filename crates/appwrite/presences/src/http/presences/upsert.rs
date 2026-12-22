use crate::http::presences::*;

params! { spec Params {
    param!("presenceId", ProjectUid, "Presence unique ID."),
    param!("userId", Field::User, "User ID."),
    param!("status", Field::Status, "Presence status."),
    param!("permissions", Field::Permissions, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("expiresAt", Field::Expiry, "Presence expiry datetime."),
    param!("metadata", Field::Metadata, "Presence metadata object."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/presences/:presenceId",
    namespace: "presences", name: "upsertPresence", sdk: "upsert",
    scopes: &["presences.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Upsert presence",
    description: "/docs/references/presences/upsert.md",
    group: "presences", auth: &["Session", "Admin"],
    params: Params, responses: &[ok!("presence")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: None,
        parameters: &[Required("presenceId"), Required("status"), Optional("permissions"), Optional("expiresAt"), Optional("metadata")],
        additional: &[SdkMethod {
            deprecated: None,
            name: "upsert",
            summary: "Upsert presence",
            description: "/docs/references/presences/upsert.md",
            auth: &["Key", "JWT"],
            parameters: &[Required("presenceId"), Required("userId"), Required("status"), Optional("permissions"), Optional("expiresAt"), Optional("metadata")],
            responses: &[ok!("presence")],
        }],
    },
    serve: Php,
);
