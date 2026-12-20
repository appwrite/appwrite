<?php

use Appwrite\Platform\Modules\Advisor\Enums\InsightCTAMethod;
use Appwrite\Platform\Modules\Advisor\Enums\InsightCTAService;
use Appwrite\Platform\Modules\Advisor\Enums\InsightSeverity;
use Appwrite\Platform\Modules\Advisor\Enums\InsightStatus;
use Appwrite\Platform\Modules\Advisor\Enums\InsightType;
use Appwrite\Platform\Modules\Advisor\Enums\ReportType;
use Appwrite\Platform\Modules\Compute\Specification;
use Utopia\System\System;

const APP_NAME = 'Appwrite';
const APP_DOMAIN = 'appwrite.io';

const APP_VIEWS_DIR = __DIR__ . '/../views';
const APP_CE_CONFIG_DIR = __DIR__ . '/../config';

// Email
const APP_EMAIL_TEAM = 'team@localhost.test'; // Default email address
const APP_EMAIL_SECURITY = ''; // Default security email address
const APP_EMAIL_LOGO_URL = 'https://cloud.appwrite.io/images/logos/appwrite-icon.png';
const APP_EMAIL_ACCENT_COLOR = '#fd366e';
const APP_EMAIL_TERMS_URL = 'https://appwrite.io/terms';
const APP_EMAIL_PRIVACY_URL = 'https://appwrite.io/privacy';
const APP_EMAIL_PLATFORM_NAME = 'Appwrite';
const APP_EMAIL_FOOTER_IMAGE_URL = 'https://appwrite.io/email/footer.png';

const APP_USERAGENT = APP_NAME . '-Server v%s. Please report abuse at %s';
const APP_MODE_DEFAULT = 'default';
const APP_MODE_ADMIN = 'admin';
const APP_PAGING_LIMIT = 12;
const APP_LIMIT_COUNT = 5000;
const APP_LIMIT_USERS = 10_000;
const APP_LIMIT_USER_PASSWORD_HISTORY = 20;
const APP_LIMIT_USER_SESSIONS_MAX = 100;
const APP_LIMIT_USER_SESSIONS_DEFAULT = 10;
const APP_LIMIT_ANTIVIRUS = 20_000_000; //20MB
const APP_LIMIT_COMPRESSION = 20_000_000; //20MB
const APP_LIMIT_ARRAY_PARAMS_SIZE = 100; // Default maximum of how many elements can there be in API parameter that expects array value
const APP_LIMIT_ARRAY_LABELS_SIZE = 1000; // Default maximum of how many labels elements can there be in API parameter that expects array value
const APP_LIMIT_ARRAY_SCOPES_SIZE = 200; // Default maximum of how many scope elements can there be in API parameter that expects array value
const APP_LIMIT_ARRAY_ELEMENT_SIZE = 4096; // Default maximum length of element in array parameter represented by maximum URL length.
const APP_LIMIT_AUDIT_REASON_LENGTH = 256; // Maximum length of the X-Appwrite-Reason header kept on an audit log
const APP_LIMIT_ROLE_LENGTH = 81; // Maximum length of a team role: `project-<projectId>-<role>` is 9 template characters around two 36-character IDs
const APP_LIMIT_SUBQUERY = 1000;
const APP_LIMIT_SUBSCRIBERS_SUBQUERY = 25;
const APP_LIMIT_REVIEWS_PULL = 100; // Reviews of one pull request the review service reads back, newest first
const APP_LIMIT_REVIEW_FINDINGS = 1000; // Findings of one pull request the review service reads back at once
const APP_LIMIT_REVIEW_AUTHORS = 5000; // Completed reviews, newest first, the author performance of a project is computed from
const APP_LIMIT_REVIEW_LEARNINGS = 100; // Learnings of a repository a review is given, oldest first
const APP_LIMIT_REALTIME_CONNECTIONS = 32; // Maximum open realtime connections per project user on one worker
const APP_LIMIT_REALTIME_MESSAGES = 600; // Maximum messages per minute on one realtime connection
const APP_LIMIT_REALTIME_GUEST_CONNECTIONS = 128; // Maximum open realtime guest connections per IP, or IPv6 /64, per project on one worker
const APP_LIMIT_MQTT_KEEP_ALIVE = 1200; // MQTT keep-alive in seconds for a client that disables it, and the longest an MQTT 5.0 client is granted

const APP_PROJECTS_SUBQUERIES = [
    'subQueryKeys',
    'subQueryWebhooks',
    'subQueryPlatforms',
    'subQueryBlocks',
];

const APP_USERS_SUBQUERIES = [
    'subQueryAuthenticators',
    'subQuerySessions',
    'subQueryTokens',
    'subQueryChallenges',
    'subQueryMemberships',
    'subQueryTargets',
    'subQueryAccountKeys',
    'subQueryPaymentMethods',
];

const APP_TEAMS_SUBQUERIES = [
    'subQueryOrganizationKeys',
];

const APP_TOPICS_SUBQUERIES = [
    'subQueryTopicTargets',
];

const APP_FUNCTIONS_SUBQUERIES = [
    'subQueryVariables',
    'subQueryProjectVariables',
];

const APP_VIDEOS_SUBQUERIES = [
    'subQueryRenditions',
    'subQueryCaptions',
    'subQueryRenditionSegments',
    'subQueryCaptionSegments',
];

const APP_DATABASES_SUBQUERIES = [
    'subQueryPolicies',
    'subQueryArchives',
];

const APP_COLLECTIONS_SUBQUERIES = [
    'subQueryAttributes',
    'subQueryIndexes',
];

const APP_LIMIT_WRITE_RATE_DEFAULT = 60; // Default maximum write rate per rate period
const APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT = 60; // Default maximum write rate period in seconds
const APP_LIMIT_LIST_DEFAULT = 25; // Default maximum number of items to return in list API calls
// Default maximum batch size for database operations. Self-hosted operators can raise this
// for their own hardware; on Cloud the plan's databasesBatchSize takes precedence.
\define('APP_LIMIT_DATABASE_BATCH', \max(1, (int) System::getEnv('_APP_LIMIT_DATABASE_BATCH', 100)));
\define('APP_LIMIT_REALTIME_SUBSCRIPTIONS', \max(1, (int) System::getEnv('_APP_LIMIT_REALTIME_SUBSCRIPTIONS', 100))); // Per realtime connection
\define('APP_LIMIT_REALTIME_CHANNELS', \max(1, (int) System::getEnv('_APP_LIMIT_REALTIME_CHANNELS', 100))); // Across all subscriptions of a realtime connection
\define('APP_LIMIT_REALTIME_QUERIES', \max(1, (int) System::getEnv('_APP_LIMIT_REALTIME_QUERIES', 100))); // Across all subscriptions of a realtime connection, counting nested ones
\define('APP_LIMIT_MQTT_CONNECTIONS', \max(1, (int) System::getEnv('_APP_LIMIT_MQTT_CONNECTIONS', 32))); // Open MQTT connections per project user on one worker, unless the plan sets mqttConnections
\define('APP_LIMIT_MQTT_FILTERS', \max(1, (int) System::getEnv('_APP_LIMIT_MQTT_FILTERS', 100))); // Topic filters in one MQTT SUBSCRIBE, unless the plan sets mqttFilters
const APP_LIMIT_DATABASE_TRANSACTION = 100; // Default maximum operations per transaction
const APP_KEY_ACCESS = 24 * 60 * 60; // 24 hours
const APP_USER_ACCESS = 24 * 60 * 60; // 24 hours
const APP_PROJECT_ACCESS = 24 * 60 * 60; // 24 hours
const APP_RESOURCE_TOKEN_ACCESS = 24 * 60 * 60; // 24 hours
const APP_FILE_ACCESS = 24 * 60 * 60; // 24 hours
const APP_CACHE_UPDATE = 24 * 60 * 60; // 24 hours
const APP_CACHE_BUSTER = 4327;
const APP_VERSION_STABLE = '2.8.1';
const APP_READINESS_MARKER = '/tmp/.appwrite-ready';
const APP_DATABASE_ATTRIBUTE_EMAIL = 'email';
const APP_DATABASE_ATTRIBUTE_ENUM = 'enum';
const APP_DATABASE_ATTRIBUTE_IP = 'ip';
const APP_DATABASE_ATTRIBUTE_DATETIME = 'datetime';
const APP_DATABASE_ATTRIBUTE_URL = 'url';
const APP_DATABASE_ATTRIBUTE_INT_RANGE = 'intRange';
const APP_DATABASE_ATTRIBUTE_BIGINT_RANGE = 'bigintRange';
const APP_DATABASE_ATTRIBUTE_FLOAT_RANGE = 'floatRange';
const APP_DATABASE_ATTRIBUTE_POINT = 'point';
const APP_DATABASE_ATTRIBUTE_LINE = 'line';
const APP_DATABASE_ATTRIBUTE_POLYGON = 'polygon';
const APP_DATABASE_ATTRIBUTE_STRING_MAX_LENGTH = 1_073_741_824; // 2^32 bits / 4 bits per char
const APP_DATABASE_TIMEOUT_MILLISECONDS_API = 15 * 1000; // 15 seconds
const APP_DATABASE_TIMEOUT_MILLISECONDS_WORKER = 300 * 1000; // 5 minutes
const APP_DATABASE_TIMEOUT_MILLISECONDS_TASK = 300 * 1000; // 5 minutes
const APP_DATABASE_QUERY_MAX_VALUES = 500;
const APP_DATABASE_QUERY_MAX_VALUES_WORKER = 5000;
const APP_DATABASE_PDO_ATTRIBUTES = [
    \PDO::ATTR_TIMEOUT => 3,
    \PDO::ATTR_DEFAULT_FETCH_MODE => \PDO::FETCH_ASSOC,
    \PDO::ATTR_ERRMODE => \PDO::ERRMODE_EXCEPTION,
    \PDO::ATTR_EMULATE_PREPARES => true,
    \PDO::ATTR_STRINGIFY_FETCHES => true,
];
const APP_DATABASE_ENCRYPT_SIZE_MIN = 150;
const APP_DATABASE_TXN_TTL_MIN = 60; // 1 minute
const APP_DATABASE_TXN_TTL_MAX = 3600; // 1 hour
const APP_DATABASE_TXN_TTL_DEFAULT = 300; // 5 minutes
const APP_DATABASE_TXN_MAX_OPERATIONS = 100; // Maximum operations per transaction
const APP_STORAGE_UPLOADS = '/storage/uploads';
const APP_STORAGE_SITES = '/storage/sites';
const APP_STORAGE_FUNCTIONS = '/storage/functions';
const APP_STORAGE_BUILDS = '/storage/builds';
const APP_STORAGE_CACHE = '/storage/cache';
const APP_STORAGE_VIDEOS = '/storage/videos'; // Durable transcoded output: renditions, captions, thumbnail timelines
const APP_STORAGE_VIDEOS_TMP = '/storage/videos-tmp'; // Scratch: source download + ffmpeg workdir, wiped per job
const APP_STORAGE_IMPORTS = '/storage/imports'; // Temporary storage for csv imports
const APP_STORAGE_DISTRIBUTION = '/storage/distribution';
const APP_STORAGE_CERTIFICATES = '/storage/certificates';
const APP_STORAGE_CONFIG = '/storage/config';
const APP_STORAGE_USER_PHOTOS = '_photos'; // User photos folder in each project's uploads; bucket IDs can't start with an underscore, so it never collides with a bucket's folder
const APP_STORAGE_TEAM_PHOTOS = '_photos_teams'; // Kept apart from user photos because a team and a user can share an ID
const APP_STORAGE_READ_BUFFER = 20 * (1000 * 1000); //20MB other names `APP_STORAGE_MEMORY_LIMIT`, `APP_STORAGE_MEMORY_BUFFER`, `APP_STORAGE_READ_LIMIT`, `APP_STORAGE_BUFFER_LIMIT`
const APP_SOCIAL_TWITTER = 'https://twitter.com/appwrite';
const APP_SOCIAL_TWITTER_HANDLE = 'appwrite';
const APP_SOCIAL_FACEBOOK = 'https://www.facebook.com/appwrite.io';
const APP_SOCIAL_LINKEDIN = 'https://www.linkedin.com/company/appwrite';
const APP_SOCIAL_INSTAGRAM = 'https://www.instagram.com/appwrite.io';
const APP_SOCIAL_GITHUB = 'https://github.com/appwrite';
const APP_SOCIAL_GITHUB_APPWRITE = 'https://github.com/appwrite/appwrite';
const APP_SOCIAL_DISCORD = 'https://appwrite.io/discord';
const APP_SOCIAL_DISCORD_CHANNEL = '564160730845151244';
const APP_SOCIAL_DEV = 'https://dev.to/appwrite';
const APP_SOCIAL_STACKSHARE = 'https://stackshare.io/appwrite';
const APP_SOCIAL_YOUTUBE = 'https://www.youtube.com/c/appwrite?sub_confirmation=1';
const APP_COMPUTE_CPUS_DEFAULT = 0.5;
const APP_COMPUTE_MEMORY_DEFAULT = 512;
const APP_COMPUTE_SPECIFICATION_DEFAULT = Specification::S_1VCPU_512MB;
const APP_SITES_BUILD_SPECIFICATION_DEFAULT = Specification::S_2VCPU_2GB;
const APP_COMPUTE_DEPLOYMENT_MAX_RETENTION = 100 * 365; // 100 years
const APP_SDK_PLATFORM_SERVER = 'server';
const APP_SDK_PLATFORM_CLIENT = 'client';
const APP_SDK_PLATFORM_CONSOLE = 'console';
const APP_SDK_PLATFORM_STATIC = 'static';
const APP_SDK_INTEGRATIONS = ['terraform']; // Server-side tools built on a generated SDK that report their own x-sdk-name
const APP_LIMIT_VCS_STATE = 4096; // Maximum length of the state the VCS authorize endpoints hand to a provider
const APP_VCS_GITHUB_USERNAME = 'Appwrite';
const APP_VCS_GITHUB_EMAIL = 'team@appwrite.io';
const APP_VCS_GITHUB_URL = 'https://github.com/TeamAppwrite';
const APP_VCS_GITEA_EMAIL = 'team@appwrite.io'; // Used to detect Appwrite's own commits
const APP_VCS_GITLAB_EMAIL = 'team@appwrite.io'; // Used to detect Appwrite's own commits
const APP_VCS_BITBUCKET_EMAIL = 'team@appwrite.io'; // Used to detect Appwrite's own commits
const APP_VCS_ORIGIN_EMAIL = 'vcs@utopia.dev'; // Used to detect commits the VCS adapter pushes over Git HTTPS
const APP_VCS_ENTIRE_EMAIL = 'vcs@utopia.dev'; // Used to detect commits the VCS adapter pushes over Git HTTPS
const APP_BRANDED_EMAIL_BASE_TEMPLATE = 'email-base-styled';

// Embeddings
const APP_EMBEDDING_BATCH_LIMIT = 100;

/**
 * JWT for Resource Tokens.
 */
const RESOURCE_TOKEN_ALGORITHM = 'HS256';
const RESOURCE_TOKEN_MAX_AGE = 86400 * 365 * 10; /* 10 years */
const RESOURCE_TOKEN_LEEWAY = 10; // 10 seconds

/**
 * Token Expiration times.
 */
const TOKEN_EXPIRATION_LOGIN_LONG = 31536000;      /* 1 year */
const TOKEN_EXPIRATION_LOGIN_SHORT = 3600;         /* 1 hour */
const TOKEN_EXPIRATION_RECOVERY = 3600;            /* 1 hour */
const TOKEN_EXPIRATION_CONFIRM = 3600 * 1;         /* 1 hour */
const TOKEN_EXPIRATION_OTP = 60 * 15;            /* 15 minutes */
const TOKEN_EXPIRATION_GENERIC = 60 * 15;        /* 15 minutes */
const TOKEN_EXPIRATION_QR = 60 * 5;              /* 5 minutes */

/**
 * Token Lengths.
 */
const TOKEN_LENGTH_MAGIC_URL = 64;
const TOKEN_LENGTH_VERIFICATION = 256;
const TOKEN_LENGTH_RECOVERY = 256;
const TOKEN_LENGTH_OAUTH2 = 64;
const TOKEN_LENGTH_QR = 64;
const TOKEN_LENGTH_SESSION = 256;

/**
 * Token Types.
 */
const TOKEN_TYPE_LOGIN = 1; // Deprecated
const TOKEN_TYPE_VERIFICATION = 2;
const TOKEN_TYPE_RECOVERY = 3;
const TOKEN_TYPE_INVITE = 4;
const TOKEN_TYPE_MAGIC_URL = 5;
const TOKEN_TYPE_PHONE = 6;
const TOKEN_TYPE_OAUTH2 = 7;
const TOKEN_TYPE_GENERIC = 8;
const TOKEN_TYPE_EMAIL = 9; // OTP
const TOKEN_TYPE_VERIFICATION_OTP = 10;
const TOKEN_TYPE_RECOVERY_OTP = 11;
const TOKEN_TYPE_PASSKEY = 12;
const TOKEN_TYPE_QR = 13;

/**
 * Type of the challenge a QR token is stored as until it is decided.
 */
const CHALLENGE_TYPE_QR = 'qr';

/**
 * QR Token Statuses.
 */
const QR_TOKEN_STATUS_PENDING = 'pending';
const QR_TOKEN_STATUS_APPROVED = 'approved';
const QR_TOKEN_STATUS_REJECTED = 'rejected';
const QR_TOKEN_STATUS_EXPIRED = 'expired'; // Never stored: a pending token past its expiry reads as expired

/**
 * Session Providers.
 */
const SESSION_PROVIDER_EMAIL = 'email';
const SESSION_PROVIDER_ANONYMOUS = 'anonymous';
const SESSION_PROVIDER_MAGIC_URL = 'magic-url';
const SESSION_PROVIDER_PHONE = 'phone';
const SESSION_PROVIDER_OAUTH2 = 'oauth2';
const SESSION_PROVIDER_TOKEN = 'token';
const SESSION_PROVIDER_SERVER = 'server';
const SESSION_PROVIDER_PASSKEY = 'passkey';
const SESSION_PROVIDER_QR = 'qr';

/**
 * Actor that performed the request (user, admin, guest, or API key).
 */
const ACTOR_TYPE_USER = 'user';
const ACTOR_TYPE_ADMIN = 'admin';
const ACTOR_TYPE_GUEST = 'guest';
const ACTOR_TYPE_HIDDEN = 'hidden';
const ACTOR_TYPE_KEY_PROJECT = 'keyProject';
const ACTOR_TYPE_KEY_ACCOUNT = 'keyAccount';
const ACTOR_TYPE_KEY_ORGANIZATION = 'keyOrganization';

/**
 * Project onboarding stage status (stored per SDK method key under project.onboarding JSON).
 */
const ONBOARDING_STATUS_COMPLETED = 'completed';
const ONBOARDING_STATUS_SKIPPED = 'skipped';

/**
 * MFA
 */
const MFA_RECENT_DURATION = 1800; // 30 mins
const PASSKEY_TOKEN_DURATION = 60;
const APP_LIMIT_USER_PASSKEYS = 10;
const APP_LIMIT_MOCK_PHONES = 10;
const SESSION_RECENT_DURATION = 600; // 10 mins


// Database name
const APP_DATABASE = 'appwrite';

// Database Reconnect
const DATABASE_RECONNECT_SLEEP = 2;
const DATABASE_RECONNECT_MAX_ATTEMPTS = 10;

// Database Worker Types
const DATABASE_TYPE_CREATE_ATTRIBUTE = 'createAttribute';
const DATABASE_TYPE_CREATE_INDEX = 'createIndex';
const DATABASE_TYPE_DELETE_ATTRIBUTE = 'deleteAttribute';
const DATABASE_TYPE_DELETE_INDEX = 'deleteIndex';
const DATABASE_TYPE_DELETE_COLLECTION = 'deleteCollection';
const DATABASE_TYPE_DELETE_DATABASE = 'deleteDatabase';

// Build Worker Types
const BUILD_TYPE_DEPLOYMENT = 'deployment';
const BUILD_TYPE_RETRY = 'retry';

// Deletion Types

\define('ENABLE_EXECUTIONS_LIMIT_ON_ROUTE', System::getEnv('_APP_EXECUTIONS_LIMIT_ON_ROUTE', 'disabled') === 'enabled');

const DELETE_TYPE_DATABASES = 'databases';
const DELETE_TYPE_DOCUMENT = 'document';
const DELETE_TYPE_COLLECTIONS = 'collections';
const DELETE_TYPE_TRANSACTIONS = 'transactions';
const DELETE_TYPE_EXPIRED_TRANSACTIONS = 'expired_transactions';
const DELETE_TYPE_PROJECTS = 'projects';
const DELETE_TYPE_SITES = 'sites';
const DELETE_TYPE_FUNCTIONS = 'functions';
const DELETE_TYPE_DEPLOYMENTS = 'deployments';
const DELETE_TYPE_USERS = 'users';
const DELETE_TYPE_TEAMS = 'teams';
const DELETE_TYPE_TEAM_PROJECTS = 'teams_projects';
const DELETE_TYPE_EXECUTIONS = 'executions';
const DELETE_TYPE_EXECUTIONS_LIMIT = 'executionsLimit';
const DELETE_TYPE_AUDIT = 'audit';
const DELETE_TYPE_ABUSE = 'abuse';
const DELETE_TYPE_REALTIME = 'realtime';
const DELETE_TYPE_BUCKETS = 'buckets';
// Must equal the collection id: the DELETE_TYPE_DOCUMENT branch of the
// deletes worker dispatches on $document->getCollection().
const DELETE_TYPE_VIDEOS = 'videos';
const DELETE_TYPE_VIDEOS_RENDITIONS = 'videosRenditions';
const DELETE_TYPE_VIDEOS_CAPTIONS = 'videosCaptions';
const DELETE_TYPE_DISTRIBUTION_APPS = 'distributionApps';
const DELETE_TYPE_DISTRIBUTION_BUILDS = 'distributionBuilds';
const DELETE_TYPE_DISTRIBUTION_ARTIFACTS = 'distributionArtifacts';
const DELETE_TYPE_DISTRIBUTION_RELEASES = 'distributionReleases';
const DELETE_TYPE_FILES = 'files';
const DELETE_TYPE_INSTALLATIONS = 'installations';
const DELETE_TYPE_RULES = 'rules';
const DELETE_TYPE_SESSIONS = 'sessions';
const DELETE_TYPE_CACHE_BY_TIMESTAMP = 'cacheByTimeStamp';
const DELETE_TYPE_CACHE_BY_RESOURCE  = 'cacheByResource';
const DELETE_TYPE_SCHEDULES = 'schedules';
const DELETE_TYPE_TOPIC = 'topic';
const DELETE_TYPE_TARGET = 'target';
const DELETE_TYPE_EXPIRED_TARGETS = 'invalid_targets';
const DELETE_TYPE_SESSION_TARGETS = 'session_targets';
const DELETE_TYPE_CSV_EXPORTS = 'csv_exports';
const DELETE_TYPE_ALERTS = 'alerts';
const DELETE_TYPE_MAINTENANCE = 'maintenance';
const DELETE_TYPE_REPORT = 'report';

// Rule statuses
const RULE_STATUS_CREATED = 'created'; // This is also the status when domain DNS verification fails.
const RULE_STATUS_CERTIFICATE_GENERATING = 'verifying';
const RULE_STATUS_CERTIFICATE_GENERATION_FAILED = 'unverified';
const RULE_STATUS_VERIFIED = 'verified';

// Rule owners
const RULE_OWNER_APPWRITE = 'Appwrite';

// Message types
const MESSAGE_SEND_TYPE_INTERNAL = 'internal';
const MESSAGE_SEND_TYPE_EXTERNAL = 'external';
// External message fan-out tuning
const MESSAGE_RECIPIENTS_PAGE_SIZE = 5000; // Recipients resolved from the database per page while streaming a send; aligned with APP_LIMIT_COUNT to minimise round-trips on large topics
const MESSAGE_SEND_CONCURRENCY = 10; // Maximum adapter send requests running concurrently within a single send job
const MESSAGE_DELIVERY_ERRORS_LIMIT = 100; // Maximum number of per-recipient delivery errors retained on a message
const MESSAGE_SEND_MAX_RETRIES = 5; // Maximum number of attempts to deliver a batch when the provider throttles or fails transiently
const MESSAGE_SEND_RETRY_DELAY = 1.0; // Base seconds for exponential backoff between batch send retries; overridable in tests for an instant suite
// Mail Types
const MAIL_TYPE_VERIFICATION = 'verification';
const MAIL_TYPE_MAGIC_SESSION = 'magicSession';
const MAIL_TYPE_RECOVERY = 'recovery';
const MAIL_TYPE_INVITATION = 'invitation';
const MAIL_TYPE_CERTIFICATE = 'certificate';
// Auth Types
const APP_AUTH_TYPE_SESSION = 'Session';
const APP_AUTH_TYPE_JWT = 'JWT';
const APP_AUTH_TYPE_KEY = 'Key';
const APP_AUTH_TYPE_ADMIN = 'Admin';
const APP_AUTH_TYPE_ORGANIZATION = 'Organization';
// Response related
const MAX_OUTPUT_CHUNK_SIZE = 10 * 1024 * 1024; // 10MB
const APP_LIMIT_UPLOAD_CHUNK_SIZE = 5 * 1024 * 1024; // 5MB
const APP_STORAGE_UPLOAD_RETENTION = 60 * 60 * 24 * 7; // Chunked uploads idle for longer are aborted by maintenance
const APP_QUEUE_FAILED_RETENTION = 60 * 60 * 24 * 7; // Failed queue jobs published longer ago are dropped by the workers' broker maintenance
const APP_LOG_LENGTH_LIMIT = 1000000; // Single source of truth for log/error length limits (matches the related attribute sizes)
const APP_FUNCTION_LOG_LENGTH_LIMIT = APP_LOG_LENGTH_LIMIT;
const APP_FUNCTION_ERROR_LENGTH_LIMIT = APP_LOG_LENGTH_LIMIT;
const APP_FUNCTION_EXECUTION_QUEUE_ALLOWANCE = 900; // Seconds an execution may wait in the queue, on top of its timeout, before the API reports it as failed
// Function headers
const FUNCTION_ALLOWLIST_HEADERS_REQUEST = ['content-type', 'agent', 'content-length', 'host', 'x-appwrite-client-ip'];
const FUNCTION_ALLOWLIST_HEADERS_RESPONSE = ['content-type', 'content-length'];
// Message types
const MESSAGE_TYPE_EMAIL = 'email';
const MESSAGE_TYPE_SMS = 'sms';
const MESSAGE_TYPE_PUSH = 'push';
// Message providers
const MESSAGE_PROVIDER_APPWRITE = 'appwrite';
const APP_PUSH_LEDGER_RETENTION = 60 * 60 * 24 * 7;
const APP_MQTT_SESSION_RECHECK = 60; // Seconds between checks of the session an MQTT connection runs on
const APP_PUSH_IMAGE_TOKEN_DURATION = 60 * 60 * 24 * 15;
// Notification types
const NOTIFICATION_TYPE_EMAIL = MESSAGE_TYPE_EMAIL;
const NOTIFICATION_TYPE_SMS = MESSAGE_TYPE_SMS;
const NOTIFICATION_TYPE_PUSH = MESSAGE_TYPE_PUSH;
const NOTIFICATION_TYPE_CONSOLE = 'console';
const NOTIFICATION_TYPE_WEBHOOK = 'webhook';
const NOTIFICATION_TRACKING_JWT_TTL = 60 * 60 * 24 * 7;
const ALERT_UNSUBSCRIBE_TTL = 60 * 60 * 24 * 90; // An alert email's unsubscribe links work as long as its alert is kept
const MAIL_TEMPLATE_ALERT = 'alert';
const MAIL_TEMPLATE_CERTIFICATE_FAILED = 'certificate-failed';
const MAIL_TEMPLATE_DATA_EXPORT = 'data-export';
const MAIL_TEMPLATE_DOMAIN_VERIFIED = 'domain-verified';
const MAIL_TEMPLATE_INVITATION = 'invitation';
const MAIL_TEMPLATE_MAGIC_URL = 'magic-url';
const MAIL_TEMPLATE_MFA_CHALLENGE = 'mfa-challenge';
const MAIL_TEMPLATE_OTP = 'otp';
const MAIL_TEMPLATE_OTP_VERIFICATION = 'otp-verification';
const MAIL_TEMPLATE_OTP_RECOVERY = 'otp-recovery';
const MAIL_TEMPLATE_RECOVERY = 'recovery';
const MAIL_TEMPLATE_SESSION_ALERT = 'session-alert';
const MAIL_TEMPLATE_SMTP_TEST = 'smtp-test';
const MAIL_TEMPLATE_VERIFICATION = 'verification';
const MAIL_TEMPLATE_WEBHOOK_FAILED = 'webhook-failed';
// API key types
const API_KEY_STANDARD = 'standard';
const API_KEY_EPHEMERAL = 'ephemeral';
const API_KEY_ORGANIZATION = 'organization';
const API_KEY_ACCOUNT = 'account';
const API_KEY_OAUTH2 = 'oauth2';

// Realtime
const CONSOLE_TAIL_CHANNEL_PREFIX = 'console.tail';

// Usage metrics
const METRIC_TEAMS = 'teams';
const METRIC_USERS = 'users';
const METRIC_WEBHOOKS_SENT  = 'webhooks.events.sent';
const METRIC_WEBHOOKS_FAILED  = 'webhooks.events.failed';
const METRIC_ALERTS_FIRED = 'alerts.fired';
const METRIC_ALERTS_RESOLVED = 'alerts.resolved';
const METRIC_AUTH_METHOD_PHONE  = 'auth.method.phone';
const METRIC_AUTH_METHOD_PHONE_COUNTRY_CODE  = METRIC_AUTH_METHOD_PHONE . '.{countryCode}';
const METRIC_MESSAGES = 'messages';
const METRIC_MESSAGES_SENT = METRIC_MESSAGES . '.sent';
const METRIC_MESSAGES_FAILED = METRIC_MESSAGES . '.failed';
const METRIC_MESSAGES_TYPE = METRIC_MESSAGES . '.{type}';
const METRIC_MESSAGES_TYPE_SENT  = METRIC_MESSAGES . '.{type}.sent';
const METRIC_MESSAGES_TYPE_FAILED  = METRIC_MESSAGES . '.{type}.failed';
const METRIC_MESSAGES_TYPE_PROVIDER = METRIC_MESSAGES . '.{type}.{provider}';
const METRIC_MESSAGES_TYPE_PROVIDER_SENT  = METRIC_MESSAGES . '.{type}.{provider}.sent';
const METRIC_MESSAGES_TYPE_PROVIDER_FAILED  = METRIC_MESSAGES . '.{type}.{provider}.failed';
const METRIC_MESSAGES_RESOURCE_TYPE = 'message';
const METRIC_SESSIONS  = 'sessions';
const METRIC_DATABASES = 'databases';
const METRIC_COLLECTIONS = 'collections';
const METRIC_DATABASES_STORAGE = 'databases.storage';
const METRIC_DOCUMENTS = 'documents';
const METRIC_DATABASES_OPERATIONS_READS  = 'databases.operations.reads';
const METRIC_DATABASES_OPERATIONS_WRITES  = 'databases.operations.writes';

// documentsdb
const METRIC_DATABASES_DOCUMENTSDB = 'documentsdb.databases';
const METRIC_COLLECTIONS_DOCUMENTSDB = 'documentsdb.collections';
const METRIC_DATABASES_STORAGE_DOCUMENTSDB = 'documentsdb.databases.storage';
const METRIC_DOCUMENTS_DOCUMENTSDB = 'documentsdb.documents';
const METRIC_DATABASES_OPERATIONS_READS_DOCUMENTSDB  = 'documentsdb.databases.operations.reads';
const METRIC_DATABASES_OPERATIONS_WRITES_DOCUMENTSDB  = 'documentsdb.databases.operations.writes';

// vectorsdb
const METRIC_DATABASES_VECTORSDB = 'vectorsdb.databases';
const METRIC_COLLECTIONS_VECTORSDB = 'vectorsdb.collections';
const METRIC_DATABASES_STORAGE_VECTORSDB = 'vectorsdb.databases.storage';
const METRIC_DOCUMENTS_VECTORSDB = 'vectorsdb.documents';
const METRIC_DATABASES_OPERATIONS_READS_VECTORSDB  = 'vectorsdb.databases.operations.reads';
const METRIC_DATABASES_OPERATIONS_WRITES_VECTORSDB  = 'vectorsdb.databases.operations.writes';
const METRIC_EMBEDDINGS_TEXT = 'embeddings.text';
const METRIC_EMBEDDINGS_MODEL_TEXT = 'embeddings.text.{embeddingModel}';
const METRIC_EMBEDDINGS_TEXT_TOTAL_ERROR = 'embeddings.text.totalErrors';
const METRIC_EMBEDDINGS_MODEL_TEXT_TOTAL_ERROR = 'embeddings.text.{embeddingModel}.totalErrors';
const METRIC_EMBEDDINGS_TEXT_TOTAL_DURATION = 'embeddings.text.totalDuration';
const METRIC_EMBEDDINGS_MODEL_TEXT_TOTAL_DURATION = 'embeddings.text.{embeddingModel}.totalDuration';
const METRIC_EMBEDDINGS_TEXT_TOTAL_TOKENS = 'embeddings.text.totalTokens';
const METRIC_EMBEDDINGS_MODEL_TEXT_TOTAL_TOKENS = 'embeddings.text.{embeddingModel}.totalTokens';
const METRIC_REVIEWS = 'reviews'; // Completed code reviews, the billed unit
const METRIC_REVIEWS_STRENGTH = 'reviews.{strength}'; // Completed code reviews at one strength, billed at its rate
const METRIC_REVIEWS_FAILED = 'reviews.failed';
const METRIC_REVIEWS_CHATS = 'reviews.chats'; // Comments the review service answered without settling a finding, billed at the chat rate
const METRIC_REVIEWS_TOKENS_INPUT = 'reviews.tokens.input'; // Model tokens behind reviews and chat answers
const METRIC_REVIEWS_TOKENS_OUTPUT = 'reviews.tokens.output';
const METRIC_REVIEWS_TOKENS_CACHED_INPUT = 'reviews.tokens.cachedInput';
const METRIC_REVIEWS_TOKENS_REASONING = 'reviews.tokens.reasoning';
const METRIC_REVIEWS_MODEL_TOKENS_INPUT = 'reviews.tokens.{model}.input';
const METRIC_REVIEWS_MODEL_TOKENS_OUTPUT = 'reviews.tokens.{model}.output';

const METRIC_BUCKETS = 'buckets';
const METRIC_STORAGE = 'storage';
const METRIC_FILES  = 'files';
const METRIC_FILES_STORAGE  = 'files.storage';
const METRIC_FILES_TRANSFORMATIONS  = 'files.transformations';
const METRIC_FILES_IMAGES_TRANSFORMED = 'files.imagesTransformed';
const METRIC_SITES = 'sites';
const METRIC_FUNCTIONS  = 'functions';
const METRIC_DEPLOYMENTS  = 'deployments';
const METRIC_DEPLOYMENTS_STORAGE  = 'deployments.storage';
const METRIC_BUILDS  = 'builds';
const METRIC_BUILDS_SUCCESS  = 'builds.success';
const METRIC_BUILDS_FAILED  = 'builds.failed';
const METRIC_BUILDS_STORAGE  = 'builds.storage';
const METRIC_BUILDS_COMPUTE  = 'builds.compute';
const METRIC_BUILDS_COMPUTE_SUCCESS  = 'builds.compute.success';
const METRIC_BUILDS_COMPUTE_FAILED  = 'builds.compute.failed';
const METRIC_BUILDS_MB_SECONDS = 'builds.mbSeconds';
const METRIC_VIDEOS = 'videos';
const METRIC_VIDEOS_STORAGE = 'videos.storage';
const METRIC_RENDITIONS = 'renditions';
const METRIC_RENDITIONS_SUCCESS = 'renditions.success';
const METRIC_RENDITIONS_FAILED = 'renditions.failed';
const METRIC_RENDITIONS_COMPUTE = 'renditions.compute';
const METRIC_DISTRIBUTION_APPS = 'distribution.apps';
const METRIC_DISTRIBUTION_CONNECTIONS = 'distribution.connections';
const METRIC_DISTRIBUTION_SIGNING_IDENTITIES = 'distribution.signingIdentities';
const METRIC_DISTRIBUTION_ARTIFACTS_STORAGE = 'distribution.artifacts.storage';
const METRIC_DISTRIBUTION_BUILDS = 'distribution.builds';
const METRIC_DISTRIBUTION_BUILDS_SUCCESS = 'distribution.builds.success';
const METRIC_DISTRIBUTION_BUILDS_FAILED = 'distribution.builds.failed';
const METRIC_DISTRIBUTION_BUILDS_PLATFORM_COMPUTE = 'distribution.builds.{platform}.compute';
const METRIC_DISTRIBUTION_BUILDS_PLATFORM_MB_SECONDS = 'distribution.builds.{platform}.mbSeconds';
const METRIC_DISTRIBUTION_BUILDS_CACHE_HITS = 'distribution.builds.cacheHits';
const METRIC_DISTRIBUTION_SIGNING = 'distribution.signing';
const METRIC_DISTRIBUTION_ARTIFACTS_INBOUND = 'distribution.artifacts.inbound';
const METRIC_DISTRIBUTION_ARTIFACTS_OUTBOUND = 'distribution.artifacts.outbound';
const METRIC_DISTRIBUTION_SUBMISSIONS = 'distribution.submissions';
const METRIC_DISTRIBUTION_SUBMISSIONS_SUCCESS = 'distribution.submissions.success';
const METRIC_DISTRIBUTION_SUBMISSIONS_FAILED = 'distribution.submissions.failed';
const METRIC_DISTRIBUTION_LISTINGS_SYNCS = 'distribution.listings.syncs';
const METRIC_EXECUTIONS  = 'executions';
const METRIC_EXECUTIONS_COMPUTE  = 'executions.compute';
const METRIC_EXECUTIONS_MB_SECONDS = 'executions.mbSeconds';
const METRIC_RESOURCE_TYPE_EXECUTIONS  = '{resourceType}.executions';
const METRIC_RESOURCE_TYPE_EXECUTIONS_COMPUTE  = '{resourceType}.executions.compute';
const METRIC_RESOURCE_TYPE_EXECUTIONS_MB_SECONDS = '{resourceType}.executions.mbSeconds';
const METRIC_RESOURCE_TYPE_BUILDS_SUCCESS  = '{resourceType}.builds.success';
const METRIC_RESOURCE_TYPE_BUILDS_FAILED  = '{resourceType}.builds.failed';
const METRIC_RESOURCE_TYPE_BUILDS_COMPUTE  = '{resourceType}.builds.compute';
const METRIC_RESOURCE_TYPE_BUILDS_COMPUTE_SUCCESS  = '{resourceType}.builds.compute.success';
const METRIC_RESOURCE_TYPE_BUILDS_COMPUTE_FAILED  = '{resourceType}.builds.compute.failed';
const METRIC_RESOURCE_TYPE_BUILDS_MB_SECONDS = '{resourceType}.builds.mbSeconds';
const METRIC_RESOURCE_TYPE_BUILDS  = '{resourceType}.builds';
const METRIC_RESOURCE_TYPE_BUILDS_STORAGE = '{resourceType}.builds.storage';
const METRIC_RESOURCE_TYPE_DEPLOYMENTS  = '{resourceType}.deployments';
const METRIC_RESOURCE_TYPE_DEPLOYMENTS_STORAGE  = '{resourceType}.deployments.storage';
const METRIC_NETWORK_REQUESTS  = 'network.requests';
const METRIC_NETWORK_INBOUND  = 'network.inbound';
const METRIC_NETWORK_OUTBOUND  = 'network.outbound';
const METRIC_MAU = 'users.mau';
const METRIC_DAU = 'users.dau';
const METRIC_WAU = 'users.wau';
const METRIC_TEAMS_MAU = 'teams.mau';
const METRIC_TEAMS_WAU = 'teams.wau';
const METRIC_TEAMS_DAU = 'teams.dau';
const METRIC_USERS_PRESENCE = 'users.presence';
const METRIC_WEBHOOKS = 'webhooks';
const METRIC_PLATFORMS = 'platforms';
const METRIC_PROVIDERS = 'providers';
const METRIC_TOPICS = 'topics';
const METRIC_TARGETS = 'targets';
const METRIC_PROVIDER_TYPE_TARGETS = '{providerType}.targets';
const METRIC_KEYS = 'keys';
const METRIC_DOMAINS = 'domains';
const METRIC_SITES_REQUESTS = 'sites.requests';
const METRIC_SITES_INBOUND = 'sites.inbound';
const METRIC_SITES_OUTBOUND = 'sites.outbound';
const METRIC_AVATARS_SCREENSHOTS_GENERATED = 'avatars.screenshotsGenerated';
const METRIC_FUNCTIONS_RUNTIME = 'functions.runtimes.{runtime}';
const METRIC_SITES_FRAMEWORK = 'sites.frameworks.{framework}';

// Realtime concurrency
// `realtime.connections` is served from the gauges table as a concurrency
// level. The same name in the events table is the raw +/-1 deltas it is folded
// from, so reads of this metric must pass an explicit $type.

// Peak is the highest 5-minute level; shorter bursts are smoothed away.
const REALTIME_CONCURRENCY_INTERVAL = '5m';

// Hold the window back so in-flight writes land first. The level is carried
// forward and never recomputed, so a delta arriving after its bucket was
// sampled is lost for good.
const REALTIME_CONCURRENCY_LAG_SECONDS = 300;

// Default for _APP_REALTIME_BOOT_TIMEOUT: longest a presence write waits at boot for the self-hosted cleanup.
const REALTIME_BOOT_TIMEOUT_SECONDS = 30;

// A realtime process whose heartbeat (every 5s) is older than this counts as gone.
const REALTIME_HEARTBEAT_WINDOW_SECONDS = 60;

// Realtime metrics
const METRIC_REALTIME_CONNECTIONS = 'realtime.connections';
const METRIC_REALTIME_CONNECTIONS_MESSAGES_SENT = 'realtime.messages.sent';
const METRIC_REALTIME_INBOUND = 'realtime.inbound';
const METRIC_REALTIME_OUTBOUND = 'realtime.outbound';

// MQTT push broker metrics (cumulative per-project counters, summed by StatsUsage)
const METRIC_MQTT_CONNECTIONS = 'mqtt.connections';
const METRIC_MQTT_MESSAGES_DELIVERED = 'mqtt.messages.delivered';
const METRIC_MQTT_MESSAGES_ACKED = 'mqtt.messages.acked';

// Resource types
const RESOURCE_TYPE_PROJECTS = 'projects';
const RESOURCE_TYPE_FUNCTIONS = 'functions';
const RESOURCE_TYPE_SITES = 'sites';
const RESOURCE_TYPE_DATABASES = 'databases';
const RESOURCE_TYPE_BUCKETS = 'buckets';
const RESOURCE_TYPE_PROVIDERS = 'providers';
const RESOURCE_TYPE_TOPICS = 'topics';
const RESOURCE_TYPE_SUBSCRIBERS = 'subscribers';
const RESOURCE_TYPE_MESSAGES = 'messages';
const RESOURCE_TYPE_EXECUTIONS = 'executions';
const RESOURCE_TYPE_VCS = 'vcs';
const RESOURCE_TYPE_USERS = 'users';
const RESOURCE_TYPE_TEAMS = 'teams';
const RESOURCE_TYPE_EMBEDDINGS_TEXT = 'embeddingsText';
const RESOURCE_TYPE_INSIGHTS = 'insights';
const RESOURCE_TYPE_REPORTS = 'reports';
const RESOURCE_TYPE_VIDEOS = 'videos';
const RESOURCE_TYPE_REVIEWS = 'reviews';
const RESOURCE_TYPE_MONITORS = 'monitors';
const RESOURCE_TYPE_ALERTS = 'alerts';
const RESOURCE_TYPE_DISTRIBUTION_APPS = 'distributionApps';

// Insight types — engine-specific so the CTA action can reference the right public API.
const ADVISOR_INSIGHT_TYPES = [
    InsightType::DATABASE_INDEX->value, // legacy databases.createIndex
    InsightType::TABLES_DB_INDEX->value, // tablesDB.createIndex
    InsightType::DOCUMENTS_DB_INDEX->value, // documentsDB.createIndex
    InsightType::VECTORS_DB_INDEX->value, // vectorsDB.createIndex
    InsightType::DATABASE_PERFORMANCE->value,
    InsightType::SITE_PERFORMANCE->value,
    InsightType::SITE_ACCESSIBILITY->value,
    InsightType::SITE_SEO->value,
    InsightType::FUNCTION_PERFORMANCE->value,
];

// Public API services (SDK namespaces) that an insight CTA's `service` can reference.
// Analyzers must pick the one matching the engine the resource lives in.
const ADVISOR_CTA_SERVICES = [
    InsightCTAService::DATABASES->value, // legacy
    InsightCTAService::TABLES_DB->value,
    InsightCTAService::DOCUMENTS_DB->value,
    InsightCTAService::VECTORS_DB->value,
];

// Public API method names that an insight CTA's `method` can reference for index suggestions.
const ADVISOR_CTA_METHODS = [
    InsightCTAMethod::CREATE_INDEX->value,
];

// Insight severities
const ADVISOR_SEVERITIES = [
    InsightSeverity::INFO->value,
    InsightSeverity::WARNING->value,
    InsightSeverity::CRITICAL->value,
];

// Insight statuses
const ADVISOR_STATUSES = [
    InsightStatus::ACTIVE->value,
    InsightStatus::DISMISSED->value,
];

// Report types
const ADVISOR_REPORT_TYPES = [
    ReportType::LIGHTHOUSE->value,
    ReportType::AUDIT->value,
    ReportType::DATABASE_ANALYZER->value,
];

// Resource types for Tokens
const TOKENS_RESOURCE_TYPE_FILES = 'files';
const TOKENS_RESOURCE_TYPE_SITES = 'sites';
const TOKENS_RESOURCE_TYPE_FUNCTIONS = 'functions';
const TOKENS_RESOURCE_TYPE_DATABASES = 'databases';

// Resource types for Schedules
const SCHEDULE_RESOURCE_TYPE_EXECUTION = 'execution';
const SCHEDULE_RESOURCE_TYPE_FUNCTION = 'function';
const SCHEDULE_RESOURCE_TYPE_MESSAGE = 'message';
const SCHEDULE_RESOURCE_TYPE_MONITOR = 'monitor';
const SCHEDULE_RESOURCE_TYPE_ESCALATION = 'escalation';
const SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_BUILD = 'distributionBuild';
const SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION = 'distributionSubmission';
const SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SIGNING_IDENTITY = 'distributionSigningIdentity';

// Monitor types, the kind of check a monitor runs; see `types` in app/config/alerts.php
const MONITOR_TYPE_USAGE = 'usage';

// Usage monitors read usage this many seconds old or older, so events still in
// flight are not missed: StatsUsage writes a batch 5 seconds after it opens and
// retries a failed one 5 seconds later, and a backed-up queue adds its own delay.
// `_APP_ALERTS_USAGE_LAG` overrides it.
const ALERTS_USAGE_LAG_SECONDS = 120;

// A gauge sample older than this is no reading at all: the resource sweep runs
// every `_APP_STATS_RESOURCES_INTERVAL` (an hour by default), so a day without a
// sample means the sweep, not the metric, has stopped.
const ALERTS_GAUGE_MAX_AGE_SECONDS = 86400;

/** Preview cookie */
const COOKIE_NAME_PREVIEW = 'a_jwt_console';

// Cache Reconnect
const CACHE_RECONNECT_MAX_RETRIES = 2;
const CACHE_RECONNECT_RETRY_DELAY = 1000;

// Project status
const PROJECT_STATUS_ACTIVE = 'active';

// Database types
const DATABASE_TYPE_LEGACY = 'legacy';
const DATABASE_TYPE_TABLESDB = 'tablesdb';
const DATABASE_TYPE_DOCUMENTSDB = 'documentsdb';
const DATABASE_TYPE_VECTORSDB = 'vectorsdb';

// CSV import/export allowed database types
const CSV_ALLOWED_DATABASE_TYPES = [
    DATABASE_TYPE_LEGACY,
    DATABASE_TYPE_TABLESDB,
    DATABASE_TYPE_VECTORSDB
];

const DATA_EXPORT_RETENTION = 60 * 60 * 24 * 7; // 1 week

// A running migration saves progress after every batch; one silent this long lost its worker
const MIGRATION_STALL_TIMEOUT = 60 * 60; // 1 hour

const VCS_DEPLOYMENT_SKIP_PATTERNS = [
    '[skip ci]',
    '[skip appwrite]',
];
