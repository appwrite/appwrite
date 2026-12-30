//! The `queries` validators of list endpoints
//! (`Appwrite\Utopia\Database\Validator\Queries\*`) and the project
//! collections of `app/config/collections`.

use std::sync::Arc;

use utopia_database::validator::queries::base::Queries;
use utopia_database::validator::query::base::QueryValidator;
use utopia_database::validator::query::cursor::Cursor;
use utopia_database::validator::query::filter::{Filter, FilterOptions};
use utopia_database::validator::query::limit::Limit;
use utopia_database::validator::query::offset::Offset;
use utopia_database::validator::query::order::Order;
use utopia_database::validator::query::select::Select;
use utopia_database::{Attribute, Document, Value};
use utopia_query::schema::ColumnType;

use super::QUERY_MAX_VALUES;

/// An attribute a list endpoint may filter and order on: `(key, type, array)`, as the
/// collection config declares it.
pub type Field = (&'static str, ColumnType, bool);

/// The attributes a list endpoint may filter and order on.
pub struct Schema {
    pub attributes: &'static [Field],
}

const STRING: ColumnType = ColumnType::String;
const BOOLEAN: ColumnType = ColumnType::Boolean;
const DATETIME: ColumnType = ColumnType::Datetime;
const INTEGER: ColumnType = ColumnType::Integer;
const FLOAT: ColumnType = ColumnType::Float;

/// `Queries\Users`.
pub const USERS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("email", STRING, false),
        ("phone", STRING, false),
        ("status", BOOLEAN, false),
        ("passwordUpdate", DATETIME, false),
        ("registration", DATETIME, false),
        ("emailVerification", BOOLEAN, false),
        ("phoneVerification", BOOLEAN, false),
        ("passwordPwned", BOOLEAN, false),
        ("labels", STRING, true),
        ("impersonator", BOOLEAN, false),
        ("accessedAt", DATETIME, false),
    ],
};

/// `Queries\Teams` (`billingPlan` is allowed, but not an attribute of the
/// project's `teams`).
pub const TEAMS: Schema = Schema { attributes: &[("name", STRING, false), ("total", INTEGER, false)] };

pub const PROJECTS: Schema = Schema {
    attributes: &[
        ("teamId", STRING, false),
        ("name", STRING, false),
        ("accessedAt", DATETIME, false),
        ("search", STRING, false),
        ("labels", STRING, true),
    ],
};

pub const PROJECTS_SELECTABLE: &[&str] = &[
    "teamInternalId",
    "teamId",
    "name",
    "region",
    "description",
    "database",
    "logo",
    "url",
    "version",
    "legalName",
    "legalCountry",
    "legalState",
    "legalCity",
    "legalAddress",
    "legalTaxId",
    "accessedAt",
    "services",
    "apis",
    "smtp",
    "templates",
    "auths",
    "oAuthProviders",
    "platforms",
    "webhooks",
    "keys",
    "search",
    "pingCount",
    "pingedAt",
    "labels",
    "prefs",
    "onboarding",
    "status",
    "encryptionKeyVersion",
];

/// `Queries\Presences`.
pub const PRESENCES: Schema = Schema {
    attributes: &[
        ("userInternalId", ColumnType::Id, false),
        ("userId", STRING, false),
        ("expiresAt", DATETIME, false),
        ("status", STRING, false),
        ("source", STRING, false),
    ],
};

/// `Queries\ErrorIssues`.
pub const ERROR_ISSUES: Schema = Schema {
    attributes: &[
        ("status", STRING, false),
        ("substatus", STRING, false),
        ("level", STRING, false),
        ("platform", STRING, false),
        ("assigneeId", STRING, false),
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("firstRelease", STRING, false),
        ("lastRelease", STRING, false),
        ("firstSeen", DATETIME, false),
        ("lastSeen", DATETIME, false),
        ("count", INTEGER, false),
        ("userCount", INTEGER, false),
        ("search", STRING, false),
    ],
};

/// `Queries\ErrorReleases`.
pub const ERROR_RELEASES: Schema = Schema {
    attributes: &[
        ("version", STRING, false),
        ("environment", STRING, false),
        ("deploymentId", STRING, false),
        ("commit", STRING, false),
        ("status", STRING, false),
        ("dateReleased", DATETIME, false),
        ("ordinal", INTEGER, false),
        ("search", STRING, false),
    ],
};

/// `Queries\ErrorArtifacts`.
pub const ERROR_ARTIFACTS: Schema = Schema {
    attributes: &[
        ("type", STRING, false),
        ("name", STRING, false),
        ("debugId", STRING, false),
        ("size", INTEGER, false),
    ],
};

/// `Queries\Notifications` on the platform database.
pub const NOTIFICATIONS: Schema = Schema {
    attributes: &[
        ("read", BOOLEAN, false),
        ("type", STRING, false),
        ("channel", STRING, false),
        ("messageId", STRING, false),
        ("projectId", STRING, false),
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("parentResourceType", STRING, false),
        ("parentResourceId", STRING, false),
        ("firstSeen", DATETIME, false),
        ("lastSeen", DATETIME, false),
        ("subjectType", STRING, false),
        ("subjectId", STRING, false),
        ("status", STRING, false),
    ],
};

/// `Queries\Schedules` on the platform database.
pub const SCHEDULES: Schema = Schema {
    attributes: &[
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("projectId", STRING, false),
        ("schedule", STRING, false),
        ("active", BOOLEAN, false),
        ("region", STRING, false),
    ],
};

/// `Queries\Rules` on the platform database.
pub const RULES: Schema = Schema {
    attributes: &[
        ("domain", STRING, false),
        ("type", STRING, false),
        ("trigger", STRING, false),
        ("deploymentResourceType", STRING, false),
        ("deploymentResourceId", STRING, false),
        ("deploymentId", STRING, false),
        ("deploymentVcsProviderBranch", STRING, false),
    ],
};

pub const FILE_TOKENS: Schema = Schema { attributes: &[("expire", DATETIME, false)] };

pub const INSTALLATIONS: Schema =
    Schema { attributes: &[("provider", STRING, false), ("organization", STRING, false)] };

/// `Queries\Webhooks` on the platform database, under the stored names.
pub const WEBHOOKS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("url", STRING, false),
        ("httpUser", STRING, false),
        ("security", BOOLEAN, false),
        ("events", STRING, true),
        ("enabled", BOOLEAN, false),
        ("logs", STRING, false),
        ("attempts", INTEGER, false),
    ],
};

/// `Queries\ReviewLearnings` on the project database.
pub const REVIEW_LEARNINGS: Schema =
    Schema { attributes: &[("repositoryId", STRING, false), ("author", STRING, false)] };

/// `Queries\ReviewRepositories` on the platform database.
pub const REVIEW_REPOSITORIES: Schema =
    Schema { attributes: &[("installationId", STRING, false), ("providerRepositoryId", STRING, false)] };

/// `Queries\ReviewEvents`.
pub const REVIEW_EVENTS: Schema = Schema { attributes: &[("type", STRING, false), ("time", DATETIME, false)] };

/// `Queries\Migrations`.
pub const MIGRATIONS: Schema = Schema {
    attributes: &[
        ("status", STRING, false),
        ("stage", STRING, false),
        ("source", STRING, false),
        ("destination", STRING, false),
        ("resources", STRING, true),
        ("statusCounters", STRING, false),
        ("resourceData", STRING, false),
        ("errors", STRING, true),
        ("resourceId", STRING, false),
        ("resourceInternalId", STRING, false),
        ("resourceType", STRING, false),
        ("parentResourceId", STRING, false),
        ("parentResourceInternalId", STRING, false),
        ("parentResourceType", STRING, false),
        ("destinationResourceId", STRING, false),
        ("destinationResourceInternalId", STRING, false),
        ("destinationResourceType", STRING, false),
    ],
};

/// `Queries\Reviews`.
pub const REVIEWS: Schema = Schema {
    attributes: &[
        ("repositoryId", STRING, false),
        ("providerPullRequestId", STRING, false),
        ("providerPullRequestAuthor", STRING, false),
        ("providerCommitHash", STRING, false),
        ("trigger", STRING, false),
        ("status", STRING, false),
        ("verdict", STRING, false),
        ("tier", STRING, false),
    ],
};

/// `Queries\Videos`.
pub const VIDEOS: Schema = Schema {
    attributes: &[
        ("bucketId", STRING, false),
        ("fileId", STRING, false),
        ("name", STRING, false),
        ("size", INTEGER, false),
        ("format", STRING, false),
        ("duration", INTEGER, false),
        ("width", INTEGER, false),
        ("height", INTEGER, false),
        ("videoCodec", STRING, false),
        ("videoBitRate", INTEGER, false),
        ("audioCodec", STRING, false),
        ("audioBitRate", INTEGER, false),
        ("search", STRING, false),
    ],
};

/// `Queries\Reports`.
pub const REPORTS: Schema = Schema {
    attributes: &[
        ("appId", STRING, false),
        ("type", STRING, false),
        ("targetType", STRING, false),
        ("target", ColumnType::Text, false),
        ("analyzedAt", DATETIME, false),
    ],
};

/// `Queries\Insights`.
pub const INSIGHTS: Schema = Schema {
    attributes: &[
        ("type", STRING, false),
        ("severity", STRING, false),
        ("status", STRING, false),
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("parentResourceType", STRING, false),
        ("parentResourceId", STRING, false),
        ("analyzedAt", DATETIME, false),
        ("dismissedAt", DATETIME, false),
        ("dismissedBy", STRING, false),
    ],
};

/// `Queries\Monitors` on the platform database.
pub const MONITORS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("type", STRING, false),
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("escalationId", STRING, false),
        ("severity", STRING, false),
        ("enabled", BOOLEAN, false),
        ("status", STRING, false),
        ("evaluatedAt", DATETIME, false),
        ("triggeredAt", DATETIME, false),
        ("search", STRING, false),
    ],
};

/// `Queries\VideoRenditions`.
pub const VIDEO_RENDITIONS: Schema = Schema {
    attributes: &[
        ("profileId", STRING, false),
        ("name", STRING, false),
        ("status", STRING, false),
        ("output", STRING, false),
        ("codec", STRING, false),
        ("width", INTEGER, false),
        ("height", INTEGER, false),
        ("videoBitRate", INTEGER, false),
        ("audioBitRate", INTEGER, false),
        ("size", INTEGER, false),
        ("startedAt", DATETIME, false),
        ("endedAt", DATETIME, false),
    ],
};

/// `Queries\VideoCaptions`: `language` is stored as `code`.
pub const VIDEO_CAPTIONS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("language", STRING, false),
        ("default", BOOLEAN, false),
        ("status", STRING, false),
        ("size", INTEGER, false),
        ("bucketId", STRING, false),
        ("fileId", STRING, false),
    ],
};

/// `Queries\Alerts` (the `monitorAlerts` collection) on the platform database.
pub const MONITOR_ALERTS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("monitorId", STRING, false),
        ("status", STRING, false),
        ("severity", STRING, false),
        ("type", STRING, false),
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("metric", STRING, false),
        ("resolvedAt", DATETIME, false),
        ("acknowledgedAt", DATETIME, false),
        ("escalationId", STRING, false),
        ("search", STRING, false),
    ],
};

/// `Queries\Escalations` on the platform database.
pub const ESCALATIONS: Schema =
    Schema { attributes: &[("name", STRING, false), ("repeat", INTEGER, false), ("search", STRING, false)] };

/// `Queries\Buckets`.
pub const BUCKETS: Schema = Schema {
    attributes: &[
        ("enabled", BOOLEAN, false),
        ("name", STRING, false),
        ("fileSecurity", BOOLEAN, false),
        ("maximumFileSize", INTEGER, false),
        ("encryption", BOOLEAN, false),
        ("antivirus", BOOLEAN, false),
        ("transformations", BOOLEAN, false),
        ("stripMetadata", BOOLEAN, false),
    ],
};

/// `Queries\Files`.
pub const FILES: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("folder", STRING, false),
        ("signature", STRING, false),
        ("mimeType", STRING, false),
        ("sizeOriginal", INTEGER, false),
        ("chunksTotal", INTEGER, false),
        ("chunksUploaded", INTEGER, false),
    ],
};

/// `Queries\Targets`.
pub const TARGETS: Schema = Schema {
    attributes: &[
        ("userId", STRING, false),
        ("providerId", STRING, false),
        ("identifier", STRING, false),
        ("providerType", STRING, false),
    ],
};

/// `Queries\Memberships`.
pub const MEMBERSHIPS: Schema = Schema {
    attributes: &[
        ("userId", STRING, false),
        ("teamId", STRING, false),
        ("invited", DATETIME, false),
        ("joined", DATETIME, false),
        ("confirm", BOOLEAN, false),
        ("roles", STRING, true),
    ],
};

/// `Queries\Identities`.
pub const IDENTITIES: Schema = Schema {
    attributes: &[
        ("userId", STRING, false),
        ("provider", STRING, false),
        ("providerUid", STRING, false),
        ("providerEmail", STRING, false),
        ("providerAccessTokenExpiry", DATETIME, false),
    ],
};

/// `Queries\Keys`.
pub const KEYS: Schema = Schema {
    attributes: &[
        ("expire", DATETIME, false),
        ("accessedAt", DATETIME, false),
        ("name", STRING, false),
        ("scopes", STRING, true),
    ],
};

/// `Queries\Passkeys` (the `authenticators` collection).
pub const PASSKEYS: Schema = Schema { attributes: &[("name", STRING, false), ("accessedAt", DATETIME, false)] };

/// `Queries\Functions` (`scheduleNext` and `schedulePrevious` are allowed, but not attributes of
/// `functions`).
pub const FUNCTIONS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("enabled", BOOLEAN, false),
        ("installationId", STRING, false),
        ("runtime", STRING, false),
        ("deploymentId", STRING, false),
        ("schedule", STRING, false),
        ("timeout", INTEGER, false),
        ("entrypoint", STRING, false),
        ("commands", STRING, false),
    ],
};

/// `Queries\Sites`.
pub const SITES: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("enabled", BOOLEAN, false),
        ("framework", STRING, false),
        ("deploymentId", STRING, false),
        ("buildCommand", STRING, false),
        ("installCommand", STRING, false),
        ("outputDirectory", STRING, false),
        ("installationId", STRING, false),
    ],
};

/// `Queries\Deployments`, which also takes `select` queries ([`DEPLOYMENTS_SELECTABLE`]).
pub const DEPLOYMENTS: Schema = Schema {
    attributes: &[
        ("type", STRING, false),
        ("sourceSize", INTEGER, false),
        ("activate", BOOLEAN, false),
        ("buildDuration", INTEGER, false),
        ("buildSize", INTEGER, false),
        ("totalSize", INTEGER, false),
        ("status", STRING, false),
    ],
};

/// What a `select` of `Queries\Deployments` may name: every attribute of `deployments`, in the
/// order the collection config declares them.
pub const DEPLOYMENTS_SELECTABLE: &[&str] = &[
    "resourceInternalId",
    "resourceId",
    "resourceType",
    "entrypoint",
    "buildCommands",
    "startCommand",
    "buildOutput",
    "sourcePath",
    "type",
    "installationId",
    "installationInternalId",
    "providerRepositoryId",
    "repositoryId",
    "repositoryInternalId",
    "providerRepositoryName",
    "providerRepositoryOwner",
    "providerRepositoryUrl",
    "providerCommitHash",
    "providerCommitAuthorUrl",
    "providerCommitAuthor",
    "providerCommitMessage",
    "providerCommitUrl",
    "providerBranch",
    "providerBranchUrl",
    "providerRootDirectory",
    "providerCommentId",
    "sourceSize",
    "sourceMetadata",
    "sourceChunksTotal",
    "sourceChunksUploaded",
    "activate",
    "screenshotLight",
    "screenshotDark",
    "buildStartedAt",
    "buildEndedAt",
    "buildDuration",
    "buildSize",
    "totalSize",
    "status",
    "buildPath",
    "buildLogs",
    "adapter",
    "fallbackFile",
];

/// `Queries\Variables`.
pub const VARIABLES: Schema = Schema {
    attributes: &[
        ("resourceType", STRING, false),
        ("resourceId", STRING, false),
        ("key", STRING, false),
        ("secret", BOOLEAN, false),
    ],
};

/// `Queries\Executions`, which names its attributes' types itself: executions are not a
/// collection of the project's database.
pub const EXECUTIONS: Schema = Schema {
    attributes: &[
        ("trigger", STRING, false),
        ("status", STRING, false),
        ("responseStatusCode", INTEGER, false),
        ("duration", FLOAT, false),
        ("requestMethod", STRING, false),
        ("requestPath", STRING, false),
        ("deploymentId", STRING, false),
    ],
};

/// `Queries\Providers`.
pub const PROVIDERS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("provider", STRING, false),
        ("type", STRING, false),
        ("enabled", BOOLEAN, false),
    ],
};

/// `Queries\Topics`.
pub const TOPICS: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("description", STRING, false),
        ("emailTotal", INTEGER, false),
        ("smsTotal", INTEGER, false),
        ("pushTotal", INTEGER, false),
    ],
};

/// `Queries\Subscribers`.
pub const SUBSCRIBERS: Schema = Schema {
    attributes: &[
        ("targetId", STRING, false),
        ("userId", STRING, false),
        ("topicId", STRING, false),
        ("providerType", STRING, false),
    ],
};

/// `Queries\Messages` (`description` is allowed, but not an attribute of `messages`).
pub const MESSAGES: Schema = Schema {
    attributes: &[
        ("providerType", STRING, false),
        ("status", STRING, false),
        ("users", STRING, true),
        ("targets", STRING, true),
        ("scheduledAt", DATETIME, false),
        ("deliveredAt", DATETIME, false),
        ("deliveredTotal", INTEGER, false),
    ],
};

/// `Queries\Platforms`: the four identifiers are stored as `key`.
pub const PLATFORMS: Schema = Schema {
    attributes: &[
        ("type", STRING, false),
        ("name", STRING, false),
        ("hostname", STRING, false),
        ("bundleIdentifier", STRING, false),
        ("applicationId", STRING, false),
        ("packageIdentifierName", STRING, false),
        ("packageName", STRING, false),
    ],
};

/// `Queries\VideoProfiles`.
pub const VIDEO_PROFILES: Schema = Schema {
    attributes: &[
        ("name", STRING, false),
        ("codec", STRING, false),
        ("width", INTEGER, false),
        ("height", INTEGER, false),
        ("videoBitRate", INTEGER, false),
        ("audioBitRate", INTEGER, false),
        ("search", STRING, false),
    ],
};

/// `Queries\Logs`: `Queries\Executions` without `trigger`.
pub const LOGS: Schema = Schema {
    attributes: &[
        ("status", STRING, false),
        ("responseStatusCode", INTEGER, false),
        ("duration", FLOAT, false),
        ("requestMethod", STRING, false),
        ("requestPath", STRING, false),
        ("deploymentId", STRING, false),
    ],
};

/// The internal attributes `Queries\Base` adds.
const INTERNAL: [(&str, ColumnType); 4] =
    [("$id", STRING), ("$createdAt", DATETIME), ("$updatedAt", DATETIME), ("$sequence", INTEGER)];

/// The attribute of a `['key' => ..., 'type' => ..., 'array' => ...]`
/// document.
fn attribute(key: &str, kind: ColumnType, array: bool) -> Attribute {
    let document = Document::from_pairs([
        ("key", Value::from(key)),
        ("type", Value::from(kind.as_str())),
        ("array", Value::Bool(array)),
    ])
    .unwrap_or_default();
    Attribute::from_document(&document).unwrap_or_else(|_| Attribute::string(key, 0))
}

impl Schema {
    /// `new Queries\Base($collection, $allowedAttributes)`.
    pub fn validator(&self) -> Queries {
        self.validator_with(&[])
    }

    /// [`Schema::validator`] that also accepts `fields`, which an edition adds.
    pub fn validator_with(&self, fields: &[Field]) -> Queries {
        Queries::new(self.validators(fields), 0)
    }

    /// The validator of a `Queries\Base` whose `isSelectQueryAllowed()`: `select` queries may
    /// name any of `selectable` (the collection's attributes), the internal ones and `$tenant`.
    pub fn validator_selecting(&self, selectable: &[&str]) -> Queries {
        let mut validators = self.validators(&[]);
        let mut attributes: Vec<Attribute> = selectable.iter().map(|key| attribute(key, STRING, false)).collect();
        attributes.extend(INTERNAL.iter().map(|(key, kind)| attribute(key, *kind, false)));
        attributes.push(attribute("$tenant", STRING, false));
        validators.push(Arc::new(Select::new(&attributes, true, false)));
        Queries::new(validators, 0)
    }

    fn validators(&self, fields: &[Field]) -> Vec<Arc<dyn QueryValidator>> {
        let mut attributes: Vec<Attribute> =
            self.attributes.iter().chain(fields).map(|(key, kind, array)| attribute(key, *kind, *array)).collect();
        attributes.extend(INTERNAL.iter().map(|(key, kind)| attribute(key, *kind, false)));
        list_validators(&attributes, INTEGER)
    }
}

/// A static list exposes only its declared fields and a string document ID.
/// Use the same attributes for validation and the in-memory collection.
pub struct StaticSchema {
    pub collection: &'static str,
    pub attributes: fn() -> Vec<Attribute>,
}

pub const CONTINENTS: StaticSchema = StaticSchema {
    collection: "continents",
    attributes: || vec![Attribute::string("name", 128), Attribute::string("code", 8)],
};

pub const COUNTRIES: StaticSchema = StaticSchema { collection: "countries", attributes: CONTINENTS.attributes };

pub const PHONES: StaticSchema = StaticSchema {
    collection: "phones",
    attributes: || {
        vec![Attribute::string("code", 16), Attribute::string("countryCode", 8), Attribute::string("countryName", 128)]
    },
};

pub const CURRENCIES: StaticSchema = StaticSchema {
    collection: "currencies",
    attributes: || {
        vec![
            Attribute::string("symbol", 16),
            Attribute::string("name", 128),
            Attribute::string("symbolNative", 16),
            Attribute::integer("decimalDigits"),
            Attribute::float("rounding"),
            Attribute::string("code", 8),
            Attribute::string("namePlural", 128),
        ]
    },
};

pub const LANGUAGES: StaticSchema = StaticSchema {
    collection: "languages",
    attributes: || {
        vec![Attribute::string("name", 128), Attribute::string("code", 8), Attribute::string("nativeName", 128)]
    },
};

pub const LOCALE_CODES: StaticSchema = StaticSchema {
    collection: "localeCodes",
    attributes: || vec![Attribute::string("code", 16), Attribute::string("name", 128)],
};

pub const RUNTIMES: StaticSchema = StaticSchema {
    collection: "runtimes",
    attributes: || {
        vec![
            Attribute::string("key", 128),
            Attribute::string("name", 128),
            Attribute::string("version", 128),
            Attribute::string("base", 256),
            Attribute::string("image", 256),
            Attribute::string("logo", 128),
            Attribute::string("supports", 128).array(true),
            Attribute::string("stage", 32),
        ]
    },
};

pub const FUNCTION_FRAMEWORKS: StaticSchema = StaticSchema {
    collection: "frameworks",
    attributes: || {
        vec![
            Attribute::string("key", 128),
            Attribute::string("name", 128),
            Attribute::string("runtimes", 128).array(true),
        ]
    },
};

pub const FUNCTION_TEMPLATES: StaticSchema = StaticSchema {
    collection: "templates",
    attributes: || {
        vec![
            Attribute::string("id", 128),
            Attribute::string("name", 256),
            Attribute::string("useCases", 128).array(true),
            Attribute::string("runtimes", 128).array(true),
        ]
    },
};

pub const SITE_FRAMEWORKS: StaticSchema = StaticSchema {
    collection: "frameworks",
    attributes: || {
        vec![
            Attribute::string("key", 128),
            Attribute::string("name", 128),
            Attribute::string("buildRuntime", 128),
            Attribute::string("runtimes", 128).array(true),
        ]
    },
};

pub const SITE_TEMPLATES: StaticSchema = StaticSchema {
    collection: "templates",
    attributes: || {
        vec![
            Attribute::string("key", 128),
            Attribute::string("name", 256),
            Attribute::string("useCases", 128).array(true),
            Attribute::string("frameworks", 128).array(true),
        ]
    },
};

// The shared static query validator supplies the ID. Provider parameters are not filterable.
pub const CONSOLE_OAUTH2_PROVIDERS: StaticSchema = StaticSchema { collection: "providers", attributes: Vec::new };

/// Each policy has its own fields, so only the ID is shared.
pub const POLICIES: StaticSchema = StaticSchema { collection: "policies", attributes: Vec::new };

pub const CONSOLE_SCOPES: StaticSchema = StaticSchema {
    collection: "scopes",
    attributes: || {
        vec![
            Attribute::string("description", 2048),
            Attribute::string("category", 128),
            Attribute::boolean("deprecated"),
        ]
    },
};

pub const VIDEO_CODECS: StaticSchema = StaticSchema {
    collection: "codecs",
    attributes: || vec![Attribute::string("name", 128), Attribute::string("outputs", 128).array(true)],
};

impl StaticSchema {
    pub fn validator(&self) -> Queries {
        let mut attributes = vec![Attribute::string("$id", 128)];
        attributes.extend((self.attributes)());
        Queries::new(list_validators(&attributes, STRING), 0)
    }
}

fn list_validators(attributes: &[Attribute], id_type: ColumnType) -> Vec<Arc<dyn QueryValidator>> {
    let filter = Filter::with_options(
        attributes,
        id_type.as_str(),
        FilterOptions { max_values_count: QUERY_MAX_VALUES, ..FilterOptions::default() },
    );
    vec![
        Arc::new(Limit::default()),
        Arc::new(Offset::default()),
        Arc::new(Cursor::default()),
        Arc::new(filter),
        Arc::new(Order::new(attributes, true, true)),
    ]
}

/// The collections of `$collections['projects']` (`projects.php` merged
/// with `common.php`, without `files`), in order.
pub const PROJECT_COLLECTIONS: &[&str] = &[
    "databases",
    "attributes",
    "indexes",
    "functions",
    "sites",
    "deployments",
    "variables",
    "migrations",
    "resourceTokens",
    "transactions",
    "transactionLogs",
    "videos",
    "videosTimelines",
    "videosRenditions",
    "videosRenditionsSegments",
    "videosProfiles",
    "videosCaptions",
    "videosCaptionsSegments",
    "videosDrmProviders",
    "videosDrmKeys",
    "reviews",
    "reviewFindings",
    "reviewLearnings",
    "reviewEvents",
    "reviewChats",
    "reviewUsage",
    "errorIssues",
    "errorReleases",
    "errorArtifacts",
    "cache",
    "users",
    "tokens",
    "authenticators",
    "challenges",
    "sessions",
    "devices",
    "identities",
    "teams",
    "memberships",
    "buckets",
    "providers",
    "messages",
    "pushLedger",
    "topics",
    "subscribers",
    "targets",
    "presenceLogs",
];

/// `Factory::projectGlobalCollections()`: the project collections and `audit`.
pub fn project_global_collections() -> Vec<String> {
    PROJECT_COLLECTIONS.iter().copied().chain(["audit"]).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {

    /// `DEPLOYMENTS_SELECTABLE` is every attribute of the `deployments` collection, in the order
    /// `app/config/collections/projects.json` declares them.
    #[test]
    fn deployments_selectable_is_the_collection_s_attributes() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/config/collections/projects.json");
        let source = std::fs::read_to_string(path).unwrap();
        let collections: serde_json::Value = serde_json::from_str(&source).unwrap();
        let keys: Vec<&str> = collections["deployments"]["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|attr| attr["key"].as_str().unwrap())
            .collect();
        assert_eq!(keys, DEPLOYMENTS_SELECTABLE);
    }

    use super::*;

    /// The top-level keys of a collections config file.
    fn keys(path: &str) -> Option<Vec<String>> {
        let source = std::fs::read_to_string(path).ok()?;
        let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&source).ok()?;
        Some(map.into_iter().map(|(k, _)| k).collect())
    }

    #[test]
    fn project_collections_match_the_config() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/collections");
        let (Some(projects), Some(common)) =
            (keys(&format!("{dir}/projects.json")), keys(&format!("{dir}/common.json")))
        else {
            return;
        };
        let config: Vec<String> = projects.into_iter().chain(common).filter(|k| k != "files").collect();
        assert_eq!(PROJECT_COLLECTIONS, config);
    }

    /// A list accepts a field an edition adds in a filter and an order, and refuses it without one.
    #[test]
    fn an_edition_adds_its_filters() {
        let accepts = |fields: &[Field], query: &str| {
            RULES.validator_with(fields).is_valid(&utopia_database::value::list([Value::from(query)]))
        };
        let filter = r#"{"method":"equal","attribute":"protocol","values":["http"]}"#;
        let order = r#"{"method":"orderDesc","attribute":"protocol"}"#;
        let select = r#"{"method":"select","values":["protocol"]}"#;
        let edition = [("protocol", STRING, false)];

        for query in [filter, order] {
            assert!(!accepts(&[], query), "{query}");
            assert!(accepts(&edition, query), "{query}");
        }
        assert!(!accepts(&edition, select));
        assert!(accepts(&[], r#"{"method":"equal","attribute":"domain","values":["example.com"]}"#));
    }

    /// The attributes of `Queries\<class>`: those of `collection` in `common.json` that its
    /// `ALLOWED_ATTRIBUTES` names, in the collection's order, as `(key, type, array)`.
    fn php_schema(class: &str, collection: &str) -> Vec<(String, String, bool)> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
        let validator =
            std::fs::read_to_string(format!("{root}/src/Appwrite/Utopia/Database/Validator/Queries/{class}.php"))
                .unwrap();
        let (_, allowed) = validator.split_once("ALLOWED_ATTRIBUTES = [").unwrap();
        let allowed: Vec<&str> = allowed
            .split_once("];")
            .unwrap()
            .0
            .split(',')
            .map(|name| name.trim().trim_matches('\''))
            .filter(|name| !name.is_empty())
            .collect();
        let config = std::fs::read_to_string(format!("{root}/app/config/collections/common.json")).unwrap();
        let collections: serde_json::Value = serde_json::from_str(&config).unwrap();
        collections[collection]["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|attr| {
                let key = attr["key"].as_str()?;
                let kind = attr["type"].as_str()?;
                let array = attr["array"].as_bool().unwrap_or(false);
                allowed.contains(&key).then(|| (key.to_owned(), kind.to_owned(), array))
            })
            .collect()
    }

    /// The Messaging schemas are `Queries\Providers`, `Topics`, `Subscribers` and `Messages`.
    #[test]
    fn messaging_schemas_are_php_s() {
        for (schema, class, collection) in [
            (&PROVIDERS, "Providers", "providers"),
            (&TOPICS, "Topics", "topics"),
            (&SUBSCRIBERS, "Subscribers", "subscribers"),
            (&MESSAGES, "Messages", "messages"),
        ] {
            let rust: Vec<(String, String, bool)> = schema
                .attributes
                .iter()
                .map(|(key, kind, array)| ((*key).to_owned(), kind.as_str().to_owned(), *array))
                .collect();
            assert_eq!(rust, php_schema(class, collection), "{class}");
        }
    }

    /// The attributes of `Queries\Sites` and `Queries\Logs`, in their order.
    #[test]
    fn sites_and_logs_are_php_s() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../src/Appwrite/Utopia/Database/Validator/Queries");
        for (file, schema) in [("Sites.php", &SITES), ("Logs.php", &LOGS)] {
            let source = std::fs::read_to_string(dir.join(file)).unwrap();
            let (_, rest) = source.split_once("ALLOWED_ATTRIBUTES = [").unwrap();
            let (list, _) = rest.split_once("];").unwrap();
            let php: Vec<&str> = list.split('\'').skip(1).step_by(2).collect();
            let rust: Vec<&str> = schema.attributes.iter().map(|(key, _, _)| *key).collect();
            assert_eq!(rust, php, "{file}");
        }
        let (logs, executions): (Vec<_>, Vec<_>) = (
            LOGS.attributes.to_vec(),
            EXECUTIONS.attributes.iter().filter(|(k, _, _)| *k != "trigger").copied().collect(),
        );
        assert_eq!(logs, executions, "a log's attribute is typed as an execution's");
    }

    fn check(schema: &Schema, queries: &[&str]) -> Result<(), String> {
        let validator = schema.validator();
        let value = Value::Array(queries.iter().map(|q| Value::from(*q)).collect());
        if validator.is_valid(&value) { Ok(()) } else { Err(validator.description()) }
    }

    #[test]
    fn messages() {
        assert!(check(&USERS, &[r#"{"method":"equal","attribute":"name","values":["x"]}"#]).is_ok());
        assert!(check(&USERS, &[r#"{"method":"contains","attribute":"labels","values":["x"]}"#]).is_ok());
        assert_eq!(
            check(&USERS, &[r#"{"method":"equal","attribute":"nope","values":["x"]}"#]).unwrap_err(),
            "Invalid query: Attribute not found in schema: nope"
        );
        assert_eq!(
            check(&USERS, &[r#"{"method":"select","values":["name"]}"#]).unwrap_err(),
            "Invalid query method: select"
        );
        assert!(check(&USERS, &[r#"{"method":"orderDesc","attribute":"$createdAt"}"#]).is_ok());
        assert!(check(&USERS, &[r#"{"method":"limit","values":[0]}"#]).is_err());
    }
}
