//! PHP-served notification SDK declarations.
use appwrite_core::platform::params::{Bool, Parameter, Uid};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

enum Field {
    Queries,
    Read,
    Token,
    Theme,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Queries => json!({"validator":"Notifications","default":[],"optional":true}),
            Self::Read => json!({"validator":"Boolean","default":null,"loose":false}),
            Self::Token => json!({"validator":"Text","max":2048,"min":0,"default":"","optional":true}),
            Self::Theme => {
                json!({"validator":"WhiteList","strict":false,"values":["system","light","dark"],"default":"system","optional":true})
            }
        }
    }
}

params! { spec List {
    param!("queries", Field::Queries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: read, type, channel, messageId, projectId, resourceType, resourceId, parentResourceType, parentResourceId, firstSeen, lastSeen, subjectType, subjectId, status"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec Update {
    param!("notificationId", Uid, "Notification ID."),
    param!("read", Field::Read, "Notification read status."),
} }
params! { spec UpdateMany {
    param!("read", Field::Read, "Notification read status."),
    param!("queries", Field::Queries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: read, type, channel, messageId, projectId, resourceType, resourceId, parentResourceType, parentResourceId, firstSeen, lastSeen, subjectType, subjectId, status"),
} }
params! { spec Logo {
    param!("jwt", Field::Token, "Tracking token."),
    param!("theme", Field::Theme, "Logo color theme."),
} }

const GROUPS: &[Group] = &[Group::Api, Group::Notifications];

pub mod bulk;
pub mod list;
pub mod logos;
pub mod update;

pub(crate) const ROUTES: &[Route] = &[list::ROUTE, update::ROUTE, bulk::update::ROUTE, logos::appwrite::get::ROUTE];
