//! The user document as typed Rust structs: what a Rust-only cache could
//! keep instead of a dynamic value. Free-form attributes (`prefs`, whose
//! shape the client picks, and `hashOptions`, whose shape the hash picks)
//! stay JSON text: a typed struct cannot name their fields.

use serde::{Deserialize, Serialize};

macro_rules! typed {
    ($(#[$m:meta])* pub struct $name:ident { $($(#[$f:meta])* pub $field:ident: $ty:ty,)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, bitcode::Encode, bitcode::Decode, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
        pub struct $name { $($(#[$f])* pub $field: $ty,)* }
    };
}

typed! {
    pub struct Target {
        #[serde(rename = "$id")] pub id: String,
        #[serde(rename = "providerType")] pub provider_type: String,
        pub identifier: String,
    }
}

typed! {
    pub struct Session {
        #[serde(rename = "$id")] pub id: String,
        #[serde(rename = "$sequence")] pub sequence: String,
        #[serde(rename = "$createdAt")] pub created_at: String,
        #[serde(rename = "$updatedAt")] pub updated_at: String,
        #[serde(rename = "$permissions")] pub permissions: Vec<String>,
        #[serde(rename = "userInternalId")] pub user_internal_id: String,
        #[serde(rename = "userId")] pub user_id: String,
        pub provider: String,
        #[serde(rename = "providerUid")] pub provider_uid: String,
        #[serde(rename = "providerAccessToken")] pub provider_access_token: String,
        #[serde(rename = "providerAccessTokenExpiry")] pub provider_access_token_expiry: Option<String>,
        #[serde(rename = "providerRefreshToken")] pub provider_refresh_token: String,
        pub secret: String,
        #[serde(rename = "userAgent")] pub user_agent: String,
        pub ip: String,
        #[serde(rename = "countryCode")] pub country_code: String,
        #[serde(rename = "osCode")] pub os_code: String,
        #[serde(rename = "osName")] pub os_name: String,
        #[serde(rename = "osVersion")] pub os_version: String,
        #[serde(rename = "clientType")] pub client_type: String,
        #[serde(rename = "clientCode")] pub client_code: String,
        #[serde(rename = "clientName")] pub client_name: String,
        #[serde(rename = "clientVersion")] pub client_version: String,
        #[serde(rename = "clientEngine")] pub client_engine: String,
        #[serde(rename = "clientEngineVersion")] pub client_engine_version: String,
        #[serde(rename = "deviceName")] pub device_name: String,
        #[serde(rename = "deviceBrand")] pub device_brand: String,
        #[serde(rename = "deviceModel")] pub device_model: String,
        pub factors: Vec<String>,
        #[serde(rename = "mfaUpdatedAt")] pub mfa_updated_at: Option<String>,
        pub expire: String,
    }
}

typed! {
    pub struct Token {
        #[serde(rename = "$id")] pub id: String,
        #[serde(rename = "$sequence")] pub sequence: String,
        #[serde(rename = "$createdAt")] pub created_at: String,
        #[serde(rename = "$updatedAt")] pub updated_at: String,
        #[serde(rename = "$permissions")] pub permissions: Vec<String>,
        #[serde(rename = "userInternalId")] pub user_internal_id: String,
        #[serde(rename = "userId")] pub user_id: String,
        #[serde(rename = "type")] pub kind: i64,
        pub secret: String,
        pub expire: String,
        #[serde(rename = "userAgent")] pub user_agent: String,
        pub ip: String,
    }
}

typed! {
    pub struct Membership {
        #[serde(rename = "$id")] pub id: String,
        #[serde(rename = "$sequence")] pub sequence: String,
        #[serde(rename = "$createdAt")] pub created_at: String,
        #[serde(rename = "$updatedAt")] pub updated_at: String,
        #[serde(rename = "$permissions")] pub permissions: Vec<String>,
        #[serde(rename = "userInternalId")] pub user_internal_id: String,
        #[serde(rename = "userId")] pub user_id: String,
        #[serde(rename = "teamInternalId")] pub team_internal_id: String,
        #[serde(rename = "teamId")] pub team_id: String,
        pub roles: Vec<String>,
        pub invited: Option<String>,
        pub joined: Option<String>,
        pub confirm: bool,
        pub secret: String,
        pub search: String,
    }
}

typed! {
    pub struct User {
        #[serde(rename = "$id")] pub id: String,
        #[serde(rename = "$sequence")] pub sequence: String,
        #[serde(rename = "$collection")] pub collection: String,
        #[serde(rename = "$createdAt")] pub created_at: String,
        #[serde(rename = "$updatedAt")] pub updated_at: String,
        #[serde(rename = "$permissions")] pub permissions: Vec<String>,
        pub name: String,
        pub email: String,
        pub phone: String,
        pub status: bool,
        pub labels: Vec<String>,
        #[serde(rename = "passwordHistory")] pub password_history: Vec<String>,
        pub password: String,
        pub hash: String,
        /// JSON text: its fields depend on the hash.
        #[serde(rename = "hashOptions")] pub hash_options: String,
        pub registration: String,
        #[serde(rename = "emailVerification")] pub email_verification: bool,
        #[serde(rename = "phoneVerification")] pub phone_verification: bool,
        pub reset: bool,
        pub mfa: bool,
        /// JSON text: the client's own shape.
        pub prefs: String,
        pub sessions: Vec<Session>,
        pub tokens: Vec<Token>,
        pub memberships: Vec<Membership>,
        pub targets: Vec<Target>,
        pub search: String,
        #[serde(rename = "accessedAt")] pub accessed_at: String,
    }
}
