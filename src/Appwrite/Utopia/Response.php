<?php

namespace Appwrite\Utopia;

use Appwrite\Utopia\Database\Documents\User as DBUser;
use Appwrite\Utopia\Fetch\BodyMultipart;
use Appwrite\Utopia\Response\Filter;
use Appwrite\Utopia\Response\Model;
use Exception;
use JsonException;
use Swoole\Http\Response as SwooleHTTPResponse;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;

/**
 * @method int getStatusCode()
 * @method Response setStatusCode(int $code = 200)
 */
class Response extends SwooleResponse
{
    public const string DISPOSITION_INLINE = 'inline';
    public const string DISPOSITION_ATTACHMENT = 'attachment';

    // General
    public const MODEL_NONE = 'none';
    public const MODEL_ANY = 'any';
    public const MODEL_LOG = 'log';
    public const MODEL_LOG_LIST = 'logList';
    public const MODEL_ERROR = 'error';
    public const MODEL_METRIC = 'metric';
    public const MODEL_METRIC_LIST = 'metricList';
    public const MODEL_METRIC_BREAKDOWN = 'metricBreakdown';
    public const MODEL_ERROR_DEV = 'errorDev';
    public const MODEL_USAGE_USERS = 'usageUsers';
    public const MODEL_USAGE_PRESENCE = 'usagePresence';
    public const MODEL_USAGE_PROJECT = 'usageProject';
    public const MODEL_USAGE_DATA_POINT = 'usageDataPoint';
    public const MODEL_USAGE_METRIC = 'usageMetric';
    public const MODEL_USAGE_EVENT_LIST = 'usageEventList';
    public const MODEL_USAGE_GAUGE_LIST = 'usageGaugeList';

    // Database
    public const MODEL_DATABASE = 'database';
    public const MODEL_DATABASE_LIST = 'databaseList';
    public const MODEL_COLLECTION = 'collection';
    public const MODEL_COLLECTION_LIST = 'collectionList';
    public const MODEL_VECTORSDB_COLLECTION = 'vectorsdbCollection';
    public const MODEL_VECTORSDB_COLLECTION_LIST = 'vectorsdbCollectionList';
    public const MODEL_EMBEDDING = 'embedding';
    public const MODEL_EMBEDDING_LIST = 'embeddingList';
    public const MODEL_TABLE = 'table';
    public const MODEL_TABLE_LIST = 'tableList';
    public const MODEL_INDEX = 'index';
    public const MODEL_INDEX_LIST = 'indexList';
    public const MODEL_COLUMN_INDEX = 'columnIndex';
    public const MODEL_COLUMN_INDEX_LIST = 'columnIndexList';
    public const MODEL_DOCUMENT = 'document';
    public const MODEL_DOCUMENT_LIST = 'documentList';
    public const MODEL_PRESENCE = 'presence';
    public const MODEL_PRESENCE_LIST = 'presenceList';
    public const MODEL_ROW = 'row';
    public const MODEL_ROW_LIST = 'rowList';

    // Notifications
    public const MODEL_NOTIFICATION = 'notification';
    public const MODEL_NOTIFICATION_LIST = 'notificationList';

    // Database Attributes
    public const MODEL_ATTRIBUTE = 'attribute';
    public const MODEL_ATTRIBUTE_LIST = 'attributeList';
    public const MODEL_ATTRIBUTE_STRING = 'attributeString';
    public const MODEL_ATTRIBUTE_INTEGER = 'attributeInteger';
    public const MODEL_ATTRIBUTE_BIGINT = 'attributeBigint';
    public const MODEL_ATTRIBUTE_FLOAT = 'attributeFloat';
    public const MODEL_ATTRIBUTE_BOOLEAN = 'attributeBoolean';
    public const MODEL_ATTRIBUTE_EMAIL = 'attributeEmail';
    public const MODEL_ATTRIBUTE_ENUM = 'attributeEnum';
    public const MODEL_ATTRIBUTE_IP = 'attributeIp';
    public const MODEL_ATTRIBUTE_URL = 'attributeUrl';
    public const MODEL_ATTRIBUTE_DATETIME = 'attributeDatetime';
    public const MODEL_ATTRIBUTE_RELATIONSHIP = 'attributeRelationship';
    public const MODEL_ATTRIBUTE_POINT = 'attributePoint';
    public const MODEL_ATTRIBUTE_LINE = 'attributeLine';
    public const MODEL_ATTRIBUTE_POLYGON = 'attributePolygon';
    public const MODEL_ATTRIBUTE_VARCHAR = 'attributeVarchar';
    public const MODEL_ATTRIBUTE_TEXT = 'attributeText';
    public const MODEL_ATTRIBUTE_MEDIUMTEXT = 'attributeMediumtext';
    public const MODEL_ATTRIBUTE_LONGTEXT = 'attributeLongtext';
    public const MODEL_ATTRIBUTE_OBJECT = 'attributeObject';
    public const MODEL_ATTRIBUTE_VECTOR = 'attributeVector';

    // Database Columns
    public const MODEL_COLUMN = 'column';
    public const MODEL_COLUMN_LIST = 'columnList';
    public const MODEL_COLUMN_STRING = 'columnString';
    public const MODEL_COLUMN_INTEGER = 'columnInteger';
    public const MODEL_COLUMN_BIGINT = 'columnBigint';
    public const MODEL_COLUMN_FLOAT = 'columnFloat';
    public const MODEL_COLUMN_BOOLEAN = 'columnBoolean';
    public const MODEL_COLUMN_EMAIL = 'columnEmail';
    public const MODEL_COLUMN_ENUM = 'columnEnum';
    public const MODEL_COLUMN_IP = 'columnIp';
    public const MODEL_COLUMN_URL = 'columnUrl';
    public const MODEL_COLUMN_DATETIME = 'columnDatetime';
    public const MODEL_COLUMN_RELATIONSHIP = 'columnRelationship';
    public const MODEL_COLUMN_POINT = 'columnPoint';
    public const MODEL_COLUMN_LINE = 'columnLine';
    public const MODEL_COLUMN_POLYGON = 'columnPolygon';
    public const MODEL_COLUMN_VARCHAR = 'columnVarchar';
    public const MODEL_COLUMN_TEXT = 'columnText';
    public const MODEL_COLUMN_MEDIUMTEXT = 'columnMediumtext';
    public const MODEL_COLUMN_LONGTEXT = 'columnLongtext';

    // Transactions
    public const MODEL_TRANSACTION = 'transaction';
    public const MODEL_TRANSACTION_LIST = 'transactionList';

    // Users
    public const MODEL_ACCOUNT = 'account';
    public const MODEL_USER = 'user';
    public const MODEL_USER_LIST = 'userList';
    public const MODEL_SESSION = 'session';
    public const MODEL_SESSION_LIST = 'sessionList';
    public const MODEL_DEVICE = 'device';
    public const MODEL_IDENTITY = 'identity';
    public const MODEL_IDENTITY_LIST = 'identityList';
    public const MODEL_TOKEN = 'token';
    public const MODEL_TOKEN_SECRET = 'tokenSecret';
    public const MODEL_QR_TOKEN = 'qrToken';
    public const MODEL_QR_TOKEN_APPROVAL = 'qrTokenApproval';
    public const MODEL_JWT = 'jwt';
    public const MODEL_PREFERENCES = 'preferences';

    // MFA
    public const MODEL_MFA_TYPE = 'mfaType';
    public const MODEL_MFA_FACTORS = 'mfaFactors';
    public const MODEL_MFA_CHALLENGE = 'mfaChallenge';
    public const MODEL_MFA_CHALLENGE_SECRET = 'mfaChallengeSecret';
    public const MODEL_MFA_RECOVERY_CODES = 'mfaRecoveryCodes';

    // Passkeys
    public const MODEL_PASSKEY = 'passkey';
    public const MODEL_PASSKEY_LIST = 'passkeyList';
    public const MODEL_PASSKEY_CHALLENGE = 'passkeyChallenge';

    // Users password algos
    public const MODEL_ALGO_MD5 = 'algoMd5';
    public const MODEL_ALGO_SHA = 'algoSha';
    public const MODEL_ALGO_SCRYPT = 'algoScrypt';
    public const MODEL_ALGO_SCRYPT_MODIFIED = 'algoScryptModified';
    public const MODEL_ALGO_BCRYPT = 'algoBcrypt';
    public const MODEL_ALGO_ARGON2 = 'algoArgon2';
    public const MODEL_ALGO_PHPASS = 'algoPhpass';

    // Storage
    public const MODEL_FILE = 'file';
    public const MODEL_FILE_LIST = 'fileList';
    public const MODEL_BUCKET = 'bucket';
    public const MODEL_BUCKET_LIST = 'bucketList';
    public const MODEL_RESOURCE_TOKEN = 'resourceToken';
    public const MODEL_RESOURCE_TOKEN_LIST = 'resourceTokenList';

    // Videos
    public const MODEL_VIDEO = 'video';
    public const MODEL_VIDEO_LIST = 'videoList';
    public const MODEL_VIDEO_CODEC = 'videoCodec';
    public const MODEL_VIDEO_CODEC_LIST = 'videoCodecList';
    public const MODEL_VIDEO_PROFILE = 'videoProfile';
    public const MODEL_VIDEO_PROFILE_LIST = 'videoProfileList';
    public const MODEL_VIDEO_RENDITION = 'videoRendition';
    public const MODEL_VIDEO_RENDITION_LIST = 'videoRenditionList';
    public const MODEL_VIDEO_CAPTION = 'videoCaption';
    public const MODEL_VIDEO_CAPTION_LIST = 'videoCaptionList';

    // Distribution
    public const MODEL_DISTRIBUTION_APP = 'distributionApp';
    public const MODEL_DISTRIBUTION_APP_LIST = 'distributionAppList';
    public const MODEL_DISTRIBUTION_TARGET = 'distributionTarget';
    public const MODEL_DISTRIBUTION_TARGET_LIST = 'distributionTargetList';
    public const MODEL_DISTRIBUTION_CONNECTION = 'distributionConnection';
    public const MODEL_DISTRIBUTION_CONNECTION_LIST = 'distributionConnectionList';
    public const MODEL_DISTRIBUTION_SIGNING_IDENTITY = 'distributionSigningIdentity';
    public const MODEL_DISTRIBUTION_SIGNING_IDENTITY_LIST = 'distributionSigningIdentityList';
    public const MODEL_DISTRIBUTION_SIGNING_IDENTITY_DOWNLOAD = 'distributionSigningIdentityDownload';
    public const MODEL_DISTRIBUTION_SIGNING_IDENTITY_FILE = 'distributionSigningIdentityFile';
    public const MODEL_DISTRIBUTION_BUILD = 'distributionBuild';
    public const MODEL_DISTRIBUTION_BUILD_LIST = 'distributionBuildList';
    public const MODEL_DISTRIBUTION_LOG = 'distributionLog';
    public const MODEL_DISTRIBUTION_LOG_LIST = 'distributionLogList';
    public const MODEL_DISTRIBUTION_ARTIFACT = 'distributionArtifact';
    public const MODEL_DISTRIBUTION_ARTIFACT_LIST = 'distributionArtifactList';
    public const MODEL_DISTRIBUTION_RELEASE = 'distributionRelease';
    public const MODEL_DISTRIBUTION_RELEASE_LIST = 'distributionReleaseList';
    public const MODEL_DISTRIBUTION_SUBMISSION = 'distributionSubmission';
    public const MODEL_DISTRIBUTION_SUBMISSION_LIST = 'distributionSubmissionList';
    public const MODEL_DISTRIBUTION_LISTING = 'distributionListing';
    public const MODEL_DISTRIBUTION_LISTING_LIST = 'distributionListingList';
    public const MODEL_DISTRIBUTION_CHECK = 'distributionCheck';
    public const MODEL_DISTRIBUTION_CHECK_LIST = 'distributionCheckList';
    public const MODEL_DISTRIBUTION_CHECK_ISSUE = 'distributionCheckIssue';

    // Locale
    public const MODEL_LOCALE = 'locale';
    public const MODEL_LOCALE_CODE = 'localeCode';
    public const MODEL_LOCALE_CODE_LIST = 'localeCodeList';
    public const MODEL_COUNTRY = 'country';
    public const MODEL_COUNTRY_LIST = 'countryList';
    public const MODEL_CONTINENT = 'continent';
    public const MODEL_CONTINENT_LIST = 'continentList';
    public const MODEL_CURRENCY = 'currency';
    public const MODEL_CURRENCY_LIST = 'currencyList';
    public const MODEL_LANGUAGE = 'language';
    public const MODEL_LANGUAGE_LIST = 'languageList';
    public const MODEL_PHONE = 'phone';
    public const MODEL_PHONE_LIST = 'phoneList';

    // Messaging
    public const MODEL_PROVIDER = 'provider';
    public const MODEL_PROVIDER_LIST = 'providerList';
    public const MODEL_MESSAGE = 'message';
    public const MODEL_MESSAGE_LIST = 'messageList';
    public const MODEL_TOPIC = 'topic';
    public const MODEL_TOPIC_LIST = 'topicList';
    public const MODEL_SUBSCRIBER = 'subscriber';
    public const MODEL_SUBSCRIBER_LIST = 'subscriberList';
    public const MODEL_TARGET = 'target';
    public const MODEL_TARGET_LIST = 'targetList';

    // Teams
    public const MODEL_TEAM = 'team';
    public const MODEL_TEAM_LIST = 'teamList';
    public const MODEL_MEMBERSHIP = 'membership';
    public const MODEL_MEMBERSHIP_LIST = 'membershipList';

    // VCS
    public const MODEL_INSTALLATION = 'installation';
    public const MODEL_INSTALLATION_LIST = 'installationList';
    public const MODEL_PROVIDER_REPOSITORY = 'providerRepository';
    public const MODEL_PROVIDER_REPOSITORY_FRAMEWORK = 'providerRepositoryFramework';
    public const MODEL_PROVIDER_REPOSITORY_FRAMEWORK_LIST = 'providerRepositoryFrameworkList';
    public const MODEL_PROVIDER_REPOSITORY_RUNTIME = 'providerRepositoryRuntime';
    public const MODEL_PROVIDER_REPOSITORY_RUNTIME_LIST = 'providerRepositoryRuntimeList';
    public const MODEL_PROVIDER_REPOSITORY_DISTRIBUTION_LIST = 'providerRepositoryDistributionList';
    public const MODEL_VCS_NAMESPACE = 'vcsNamespace';
    public const MODEL_VCS_NAMESPACE_LIST = 'vcsNamespaceList';
    public const MODEL_BRANCH = 'branch';
    public const MODEL_BRANCH_LIST = 'branchList';
    public const MODEL_DETECTION_FRAMEWORK = 'detectionFramework';
    public const MODEL_DETECTION_DISTRIBUTION = 'detectionDistribution';
    public const MODEL_DETECTION_VARIABLE = 'detectionVariable';
    public const MODEL_DETECTION_RUNTIME = 'detectionRuntime';
    public const MODEL_VCS_CONTENT = 'vcsContent';
    public const MODEL_VCS_CONTENT_LIST = 'vcsContentList';

    // Sites
    public const MODEL_SITE = 'site';
    public const MODEL_SITE_LIST = 'siteList';
    public const MODEL_FRAMEWORK = 'framework';
    public const MODEL_FRAMEWORK_LIST = 'frameworkList';
    public const MODEL_FRAMEWORK_ADAPTER = 'frameworkAdapter';
    public const MODEL_FUNCTION_FRAMEWORK = 'functionFramework';
    public const MODEL_FUNCTION_FRAMEWORK_LIST = 'functionFrameworkList';
    public const MODEL_TEMPLATE_SITE = 'templateSite';
    public const MODEL_TEMPLATE_SITE_LIST = 'templateSiteList';
    public const MODEL_TEMPLATE_FRAMEWORK = 'templateFramework';

    // Functions
    public const MODEL_FUNCTION = 'function';
    public const MODEL_FUNCTION_LIST = 'functionList';
    public const MODEL_RUNTIME = 'runtime';
    public const MODEL_RUNTIME_LIST = 'runtimeList';
    public const MODEL_DEPLOYMENT = 'deployment';
    public const MODEL_DEPLOYMENT_LIST = 'deploymentList';
    public const MODEL_EXECUTION = 'execution';
    public const MODEL_EXECUTION_LIST = 'executionList';
    public const MODEL_HEADERS = 'headers';
    public const MODEL_SPECIFICATION = 'specification';
    public const MODEL_SPECIFICATION_LIST = 'specificationList';
    public const MODEL_TEMPLATE_FUNCTION = 'templateFunction';
    public const MODEL_TEMPLATE_FUNCTION_LIST = 'templateFunctionList';
    public const MODEL_TEMPLATE_RUNTIME = 'templateRuntime';
    public const MODEL_TEMPLATE_VARIABLE = 'templateVariable';

    // Proxy
    public const MODEL_PROXY_RULE = 'proxyRule';
    public const MODEL_PROXY_RULE_LIST = 'proxyRuleList';
    public const MODEL_PROXY_RULE_RECORD = 'proxyRuleRecord';
    public const MODEL_PROXY_RULE_RECORD_REGION = 'proxyRuleRecordRegion';

    // Schedules
    public const MODEL_SCHEDULE = 'schedule';
    public const MODEL_SCHEDULE_LIST = 'scheduleList';

    // Migrations
    public const MODEL_MIGRATION = 'migration';
    public const MODEL_MIGRATION_LIST = 'migrationList';
    public const MODEL_MIGRATION_REPORT = 'migrationReport';
    public const MODEL_MIGRATION_FIREBASE_PROJECT = 'firebaseProject';
    public const MODEL_MIGRATION_FIREBASE_PROJECT_LIST = 'firebaseProjectList';

    // Project
    public const MODEL_PROJECT = 'project';
    public const MODEL_PROJECT_LIST = 'projectList';
    public const MODEL_STAGE = 'stage';
    public const MODEL_STAGE_LIST = 'stageList';
    public const MODEL_PROJECT_AUTH_METHOD = 'projectAuthMethod';
    public const MODEL_PROJECT_SERVICE = 'projectService';
    public const MODEL_PROJECT_PROTOCOL = 'projectProtocol';
    public const MODEL_WEBHOOK = 'webhook';
    public const MODEL_WEBHOOK_LIST = 'webhookList';
    public const MODEL_MONITOR = 'monitor';
    public const MODEL_MONITOR_LIST = 'monitorList';
    public const MODEL_ALERT = 'alert';
    public const MODEL_ALERT_LIST = 'alertList';
    public const MODEL_ESCALATION = 'escalation';
    public const MODEL_ESCALATION_LIST = 'escalationList';
    public const MODEL_ESCALATION_STEP = 'escalationStep';
    public const MODEL_KEY = 'key';
    public const MODEL_KEY_LIST = 'keyList';
    public const MODEL_EPHEMERAL_KEY = 'ephemeralKey';
    public const MODEL_TRANSFER = 'transfer';
    public const MODEL_TRANSFER_LIST = 'transferList';
    public const MODEL_MOCK_NUMBER = 'mockNumber';
    public const MODEL_MOCK_NUMBER_LIST = 'mockNumberList';
    public const MODEL_POLICY_LIST = 'policyList';
    public const MODEL_POLICY_PASSWORD_DICTIONARY = 'policyPasswordDictionary';
    public const MODEL_POLICY_PASSWORD_HISTORY = 'policyPasswordHistory';
    public const MODEL_POLICY_PASSWORD_STRENGTH = 'policyPasswordStrength';
    public const MODEL_POLICY_PASSWORD_PERSONAL_DATA = 'policyPasswordPersonalData';
    public const MODEL_POLICY_PASSWORD_PWNED = 'policyPasswordPwned';
    public const MODEL_POLICY_PASSWORD_ROTATION = 'policyPasswordRotation';
    public const MODEL_POLICY_SESSION_ALERT = 'policySessionAlert';
    public const MODEL_POLICY_SESSION_DURATION = 'policySessionDuration';
    public const MODEL_POLICY_SESSION_INVALIDATION = 'policySessionInvalidation';
    public const MODEL_POLICY_SESSION_LIMIT = 'policySessionLimit';
    public const MODEL_POLICY_USER_LIMIT = 'policyUserLimit';
    public const MODEL_POLICY_MEMBERSHIP_PRIVACY = 'policyMembershipPrivacy';
    public const MODEL_POLICY_MFA_FACTORS = 'policyMfaFactors';
    public const MODEL_POLICY_DENY_ALIASED_EMAIL = 'policyDenyAliasedEmail';
    public const MODEL_POLICY_DENY_DISPOSABLE_EMAIL = 'policyDenyDisposableEmail';
    public const MODEL_POLICY_DENY_FREE_EMAIL = 'policyDenyFreeEmail';
    public const MODEL_POLICY_DENY_CORPORATE_EMAIL = 'policyDenyCorporateEmail';
    public const MODEL_POLICY_DENY_REALTIME_GUESTS = 'policyDenyRealtimeGuests';
    public const MODEL_POLICY_PASSKEY = 'policyPasskey';
    public const MODEL_POLICY_ACCOUNT_DEVICES = 'policyAccountDevices';
    public const MODEL_AUTH_PROVIDER = 'authProvider';
    public const MODEL_AUTH_PROVIDER_LIST = 'authProviderList';
    public const MODEL_PLATFORM_APPLE = 'platformApple';
    public const MODEL_PLATFORM_ANDROID = 'platformAndroid';
    public const MODEL_PLATFORM_WINDOWS = 'platformWindows';
    public const MODEL_PLATFORM_LINUX = 'platformLinux';
    public const MODEL_PLATFORM_WEB = 'platformWeb';
    public const MODEL_PLATFORM_LIST = 'platformList';
    public const MODEL_VARIABLE = 'variable';
    public const MODEL_VARIABLE_LIST = 'variableList';
    public const MODEL_EMAIL_TEMPLATE = 'emailTemplate';
    public const MODEL_EMAIL_TEMPLATE_LIST = 'emailTemplateList';
    public const MODEL_OAUTH2_GITHUB = 'oAuth2Github';
    public const MODEL_OAUTH2_DISCORD = 'oAuth2Discord';
    public const MODEL_OAUTH2_FIGMA = 'oAuth2Figma';
    public const MODEL_OAUTH2_DROPBOX = 'oAuth2Dropbox';
    public const MODEL_OAUTH2_DAILYMOTION = 'oAuth2Dailymotion';
    public const MODEL_OAUTH2_BITBUCKET = 'oAuth2Bitbucket';
    public const MODEL_OAUTH2_BITLY = 'oAuth2Bitly';
    public const MODEL_OAUTH2_BOX = 'oAuth2Box';
    public const MODEL_OAUTH2_AUTODESK = 'oAuth2Autodesk';
    public const MODEL_OAUTH2_GOOGLE = 'oAuth2Google';
    public const MODEL_OAUTH2_CLOUDFLARE = 'oAuth2Cloudflare';
    public const MODEL_OAUTH2_HUGGINGFACE = 'oAuth2HuggingFace';
    public const MODEL_OAUTH2_INSTAGRAM = 'oAuth2Instagram';
    public const MODEL_OAUTH2_PATREON = 'oAuth2Patreon';
    public const MODEL_OAUTH2_STRAVA = 'oAuth2Strava';
    public const MODEL_OAUTH2_VK = 'oAuth2VK';
    public const MODEL_OAUTH2_NETLIFY = 'oAuth2Netlify';
    public const MODEL_OAUTH2_CLERK = 'oAuth2Clerk';
    public const MODEL_OAUTH2_SUPABASE = 'oAuth2Supabase';
    public const MODEL_OAUTH2_RAILWAY = 'oAuth2Railway';
    public const MODEL_OAUTH2_REDDIT = 'oAuth2Reddit';
    public const MODEL_OAUTH2_VERCEL = 'oAuth2Vercel';
    public const MODEL_OAUTH2_ATLASSIAN = 'oAuth2Atlassian';
    public const MODEL_OAUTH2_LINE = 'oAuth2Line';
    public const MODEL_OAUTH2_LINEAR = 'oAuth2Linear';
    public const MODEL_OAUTH2_ROBLOX = 'oAuth2Roblox';
    public const MODEL_OAUTH2_WORKOS = 'oAuth2WorkOS';
    public const MODEL_OAUTH2_ZOOM = 'oAuth2Zoom';
    public const MODEL_OAUTH2_ZOHO = 'oAuth2Zoho';
    public const MODEL_OAUTH2_YANDEX = 'oAuth2Yandex';
    public const MODEL_OAUTH2_X = 'oAuth2X';
    public const MODEL_OAUTH2_WORDPRESS = 'oAuth2WordPress';
    public const MODEL_OAUTH2_WEBFLOW = 'oAuth2Webflow';
    public const MODEL_OAUTH2_TWITCH = 'oAuth2Twitch';
    public const MODEL_OAUTH2_STRIPE = 'oAuth2Stripe';
    public const MODEL_OAUTH2_SPOTIFY = 'oAuth2Spotify';
    public const MODEL_OAUTH2_SLACK = 'oAuth2Slack';
    public const MODEL_OAUTH2_PODIO = 'oAuth2Podio';
    public const MODEL_OAUTH2_NOTION = 'oAuth2Notion';
    public const MODEL_OAUTH2_SALESFORCE = 'oAuth2Salesforce';
    public const MODEL_OAUTH2_YAHOO = 'oAuth2Yahoo';
    public const MODEL_OAUTH2_LINKEDIN = 'oAuth2Linkedin';
    public const MODEL_OAUTH2_DISQUS = 'oAuth2Disqus';
    public const MODEL_OAUTH2_AMAZON = 'oAuth2Amazon';
    public const MODEL_OAUTH2_ETSY = 'oAuth2Etsy';
    public const MODEL_OAUTH2_FACEBOOK = 'oAuth2Facebook';
    public const MODEL_OAUTH2_TRADESHIFT = 'oAuth2Tradeshift';
    public const MODEL_OAUTH2_PAYPAL = 'oAuth2Paypal';
    public const MODEL_OAUTH2_GITLAB = 'oAuth2Gitlab';
    public const MODEL_OAUTH2_APPWRITE = 'oAuth2Appwrite';
    public const MODEL_OAUTH2_AUTHENTIK = 'oAuth2Authentik';
    public const MODEL_OAUTH2_AUTH0 = 'oAuth2Auth0';
    public const MODEL_OAUTH2_FUSIONAUTH = 'oAuth2FusionAuth';
    public const MODEL_OAUTH2_KEYCLOAK = 'oAuth2Keycloak';
    public const MODEL_OAUTH2_OIDC = 'oAuth2Oidc';
    public const MODEL_OAUTH2_APPLE = 'oAuth2Apple';
    public const MODEL_OAUTH2_OKTA = 'oAuth2Okta';
    public const MODEL_OAUTH2_KICK = 'oAuth2Kick';
    public const MODEL_OAUTH2_MICROSOFT = 'oAuth2Microsoft';
    public const MODEL_OAUTH2_RESEND = 'oAuth2Resend';
    public const MODEL_OAUTH2_BIRD = 'oAuth2Bird';
    public const MODEL_OAUTH2_TIKTOK = 'oAuth2TikTok';
    public const MODEL_OAUTH2_KAKAO = 'oAuth2Kakao';
    public const MODEL_OAUTH2_NAVER = 'oAuth2Naver';
    public const MODEL_OAUTH2_VIPPS = 'oAuth2Vipps';
    public const MODEL_OAUTH2_PROVIDER_LIST = 'oAuth2ProviderList';

    // Health
    public const MODEL_HEALTH_STATUS = 'healthStatus';
    public const MODEL_HEALTH_VERSION = 'healthVersion';
    public const MODEL_HEALTH_QUEUE = 'healthQueue';
    public const MODEL_HEALTH_TIME = 'healthTime';
    public const MODEL_HEALTH_ANTIVIRUS = 'healthAntivirus';
    public const MODEL_HEALTH_CERTIFICATE = 'healthCertificate';
    public const MODEL_HEALTH_STATUS_LIST = 'healthStatusList';

    // Advisor
    public const MODEL_INSIGHT = 'insight';
    public const MODEL_INSIGHT_LIST = 'insightList';
    public const MODEL_INSIGHT_CTA = 'insightCTA';
    public const MODEL_REPORT = 'report';
    public const MODEL_REPORT_LIST = 'reportList';

    // Reviews
    public const MODEL_REVIEW = 'review';
    public const MODEL_REVIEW_LIST = 'reviewList';
    public const MODEL_REVIEW_FINDING = 'reviewFinding';
    public const MODEL_REVIEW_EVENT = 'reviewEvent';
    public const MODEL_REVIEW_EVENT_LIST = 'reviewEventList';
    public const MODEL_REVIEW_REPOSITORY = 'reviewRepository';
    public const MODEL_REVIEW_REPOSITORY_LIST = 'reviewRepositoryList';
    public const MODEL_REVIEW_AUTHOR = 'reviewAuthor';
    public const MODEL_REVIEW_AUTHOR_LIST = 'reviewAuthorList';
    public const MODEL_REVIEW_CATEGORY = 'reviewCategory';
    public const MODEL_REVIEW_CATEGORY_LIST = 'reviewCategoryList';
    public const MODEL_REVIEW_SUMMARY = 'reviewSummary';
    public const MODEL_REVIEW_PERIOD = 'reviewPeriod';
    public const MODEL_REVIEW_DAY = 'reviewDay';
    public const MODEL_REVIEW_REPOSITORY_SUMMARY = 'reviewRepositorySummary';
    public const MODEL_REVIEW_LEARNING = 'reviewLearning';
    public const MODEL_REVIEW_LEARNING_LIST = 'reviewLearningList';

    // Console
    public const MODEL_CONSOLE_VARIABLES = 'consoleVariables';
    public const MODEL_CONSOLE_OAUTH2_PROVIDER_PARAMETER = 'consoleOAuth2ProviderParameter';
    public const MODEL_CONSOLE_OAUTH2_PROVIDER = 'consoleOAuth2Provider';
    public const MODEL_CONSOLE_OAUTH2_PROVIDER_LIST = 'consoleOAuth2ProviderList';
    public const MODEL_CONSOLE_KEY_SCOPE = 'consoleKeyScope';
    public const MODEL_CONSOLE_KEY_SCOPE_LIST = 'consoleKeyScopeList';

    // Tests (keep last)
    public const MODEL_MOCK = 'mock';

    /**
     * @var array<Filter>
     */
    protected array $filters = [];

    /**
     * @var array
     */
    protected array $payload = [];

    /**
     * @var bool
     */
    protected bool $showSensitive = false;

    protected bool $hideCredentials = false;

    /**
     * @var array<string, Model>
     */
    protected static array $models = [];

    /**
     * Response constructor.
     *
     * @param SwooleHTTPResponse $response Native response to be passed to parent constructor
     */
    public function __construct(SwooleHTTPResponse $response)
    {
        parent::__construct($response);
    }

    /**
     * HTTP content types
     */
    public const CONTENT_TYPE_YAML = 'application/x-yaml';
    public const CONTENT_TYPE_NULL = 'null';
    public const CONTENT_TYPE_MULTIPART = 'multipart/form-data';

    /**
     * Register a model
     *
     * @param Model $model
     * @return void
     */
    public static function setModel(Model $model): void
    {
        self::$models[$model->getType()] = $model;
    }

    /**
     * Get Model Object
     *
     * @param string $key
     * @return Model
     * @throws Exception
     */
    public function getModel(string $key): Model
    {
        if (!isset(self::$models[$key])) {
            throw new Exception('Undefined model: ' . $key);
        }

        return self::$models[$key];
    }

    /**
     * Get Models List
     *
     * @return Model[]
     */
    public function getModels(): array
    {
        return self::$models;
    }

    /**
     * Check if a model exists
     *
     * @param string $key
     * @return bool
     */
    public static function hasModel(string $key): bool
    {
        return isset(self::$models[$key]);
    }

    public function applyFilters(array $data, string $model, Document $raw): array
    {
        foreach ($this->filters as $filter) {
            $filter->setRawContent($raw);
            $data = $filter->parse($data, $model);
        }

        return $data;
    }

    /**
     * Validate response objects and outputs
     *  the response according to given format type
     *
     * @param Document $document
     * @param string $model
     *
     * return void
     * @throws Exception
     */
    public function dynamic(Document $document, string $model): void
    {
        if (
            $this->impersonatorUser !== null
            && $model === self::MODEL_ACCOUNT
            && $this->user !== null
            && $document->getId() === $this->user->getId()
        ) {
            $document = clone $document;
            $document->setAttribute('impersonatorUserId', $this->impersonatorUser->getId());
        }

        // output() clones the document itself, filters get their own copy as raw content
        $output = $this->output($document, $model);
        if ($this->hasFilters()) {
            $output = $this->applyFilters($output, $model, raw: clone $document);
        }

        switch ($this->getContentType()) {
            case self::CONTENT_TYPE_JSON:
                try {
                    $this->json(!empty($output) ? $output : new \stdClass());
                } catch (JsonException $e) {
                    throw new Exception('Failed to parse response: ' . $e->getMessage(), 400);
                }
                break;

            case self::CONTENT_TYPE_YAML:
                $this->yaml(!empty($output) ? $output : new \stdClass());
                break;

            case self::CONTENT_TYPE_NULL:
                break;

            case self::CONTENT_TYPE_MULTIPART:
                $this->multipart(!empty($output) ? $output : new \stdClass());
                break;

            default:
                if ($model === self::MODEL_NONE) {
                    $this->noContent();
                } else {
                    $this->json(!empty($output) ? $output : new \stdClass());
                }
                break;
        }
    }

    /**
     * Generate valid response object from document data
     *
     * @param Document $document
     * @param string $model
     *
     * return array
     * @return array
     * @throws Exception
     */
    public function output(Document $document, string $model): array
    {
        $data       = clone $document;
        $model      = $this->getModel($model);
        $output     = [];

        foreach ($data as $attribute => $value) {
            if ($value instanceof \BackedEnum) {
                $data->setAttribute($attribute, $value->value);
            }
        }

        $data = $model->filter($data);

        if ($model->isAny()) {
            $this->payload = $data->getArrayCopy();

            return $this->payload;
        }

        foreach ($model->getRules() as $key => $rule) {
            if (!$data->isSet($key) && $rule['required']) { // do not set attribute in response if not required
                if (\array_key_exists('default', $rule)) {
                    $data->setAttribute($key, $rule['default']);
                } else {
                    throw new Exception('Model ' . $model->getName() . ' is missing response key: ' . $key);
                }
            }

            if (!$data->isSet($key) && !$rule['required']) { // set output key null if data key is not set and required is false
                $output[$key] = null;
                continue;
            }

            if ($rule['array']) {
                if (!\is_array($data[$key])) {
                    throw new Exception($key . ' must be an array of type ' . $rule['type']);
                }

                foreach ($data[$key] as $index => $item) {
                    if (\is_array($item) && !\is_array($rule['type']) && self::hasModel($rule['type'])) {
                        $item = new Document($item);
                    }

                    if ($item instanceof Document) {
                        $ruleType = null;

                        if (\is_array($rule['type'])) {
                            foreach ($rule['type'] as $type) {
                                if ($this->getModel($type)->matches($item)) {
                                    $ruleType = $type;
                                    break;
                                }
                            }
                        } else {
                            $ruleType = $rule['type'];
                        }

                        if ($ruleType === null || !self::hasModel($ruleType)) {
                            $typeValue = $item->getAttribute('type');
                            if ($typeValue instanceof \BackedEnum) {
                                $typeValue = $typeValue->value;
                            }
                            throw new Exception('Missing model for rule: ' . ($ruleType ?? 'null') . ' (key: ' . $key . ', type: ' . (\is_scalar($typeValue) ? (string) $typeValue : \get_debug_type($typeValue)) . ')');
                        }

                        $data[$key][$index] = $this->output($item, $ruleType);
                    }
                }
            } else {
                if ($data[$key] instanceof Document) {
                    $data[$key] = $this->output($data[$key], $rule['type']);
                }
            }

            if ($rule['sensitive']) {
                $roles = $this->authorization->getRoles();
                $user = $this->user ?? new DBUser();
                $isPrivilegedUser = $user->isPrivileged($roles);
                $isAppUser = $user->isKey($roles);

                if ((!$isPrivilegedUser && !$isAppUser) && !$this->showSensitive) {
                    $data->setAttribute($key, '');
                }
            }

            if ($rule['credential'] && ($this->hideCredentials || $this->impersonatorUser !== null)) {
                $data->setAttribute($key, $rule['default'] ?? '');
            }

            if ($rule['type'] === Model::TYPE_DATETIME) {
                $data->setAttribute($key, $rule['array']
                    ? \array_map(Model::formatDatetime(...), $data[$key])
                    : Model::formatDatetime($data[$key]));
            }

            $output[$key] = $data[$key];
        }

        $this->payload = $output;

        return $this->payload;
    }

    /**
     * Output response
     *
     * Generate HTTP response output including the response header (+cookies) and body and prints them.
     *
     * @param string $body
     *
     * @return void
     */
    public function file(string $body = ''): void
    {
        $this->payload = [
            'payload' => $body
        ];

        $this->send($body);
    }

    /**
     * YAML
     *
     * This helper is for sending YAML HTTP response.
     * It sets relevant content type header ('application/x-yaml') and convert a PHP array ($data) to valid YAML using native yaml_parse
     *
     * @see https://en.wikipedia.org/wiki/YAML
     *
     * @param array $data
     *
     * @return void
     * @throws Exception
     */
    public function yaml(array $data): void
    {
        if (!extension_loaded('yaml')) {
            throw new Exception('Missing yaml extension. Learn more at: https://www.php.net/manual/en/book.yaml.php');
        }

        $this
            ->setContentType(Response::CONTENT_TYPE_YAML)
            ->send(\yaml_emit($data, YAML_UTF8_ENCODING));
    }

    /**
     * Multipart
     *
     * This helper is for sending multipart/form-data HTTP response.
     * It sets relevant content type header ('multipart/form-data') and convert a PHP array ($data) to valid Multipart using BodyMultipart
     *
     * @param array $data
     *
     * @return void
     */
    public function multipart(array $data): void
    {
        $multipart = new BodyMultipart();
        foreach ($data as $key => $value) {
            $multipart->setPart($key, $value);
        }

        $this
            ->setContentType($multipart->exportHeader())
            ->send($multipart->exportBody());
    }

    /**
     * JSON
     *
     * This helper is for sending JSON HTTP response.
     * It sets relevant content type header ('application/json') and convert a PHP array ($data) to valid JSON using native json_encode
     *
     * @see http://en.wikipedia.org/wiki/JSON
     *
     * @param  mixed  $data
     * @return void
     */
    public function json($data): void
    {
        if (!is_array($data) && !$data instanceof \stdClass) {
            throw new \Exception('Response body is not a valid JSON object.');
        }

        $this->payload = \is_array($data) ? $data : (array) $data;

        $this
            ->setContentType(Response::CONTENT_TYPE_JSON, self::CHARSET_UTF8)
            ->send(\json_encode($data, JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR));
    }

    /**
     * @return array
     */
    public function getPayload(): array
    {
        return $this->payload;
    }

    /**
     * Set the sent flag on the response. Pass false to allow reuse
     * (e.g. batched GraphQL queries), true to prevent further writes.
     */
    public function setSent(bool $sent): static
    {
        $this->sent = $sent;
        return $this;
    }

    /**
     * Function to add a response filter, the order of filters are first in - first out.
     *
     * @param $filter - the response filter to set
     *
     * @return void
     */
    public function addFilter(Filter $filter): void
    {
        $this->filters[] = $filter;
    }

    /**
     * Return the currently set filters
     *
     * @return array<Filter>
     */
    public function getFilters(): array
    {
        return $this->filters;
    }

    /**
     * Check if a filter has been set
     *
     * @return bool
     */
    public function hasFilters(): bool
    {
        return !empty($this->filters);
    }

    /**
     * Wrapper to show sensitive data in response
     *
     * @param callable(): array $callback The callback to show sensitive information for
     * @return array
     */
    public function showSensitive(callable $callback): array
    {
        $previous = $this->showSensitive;

        try {
            $this->showSensitive = true;
            return $callback();
        } finally {
            $this->showSensitive = $previous;
        }
    }

    private ?Authorization $authorization = null;
    private ?DBUser $user = null;
    private ?Document $impersonatorUser = null;

    public function setAuthorization(Authorization $authorization): void
    {
        $this->authorization = $authorization;
    }

    public function setUser(DBUser $user): void
    {
        $this->user = $user;
    }

    public function setHideCredentials(bool $hideCredentials): void
    {
        $this->hideCredentials = $hideCredentials;
    }

    public function setImpersonatorUser(Document $impersonatorUser): void
    {
        $this->impersonatorUser = $impersonatorUser->isEmpty() ? null : $impersonatorUser;
    }

    /**
     * RFC 6266 disposition with a printable ASCII fallback and an RFC 5987 UTF-8 name.
     */
    public function setContentDisposition(string $type, string $filename): static
    {
        $fallback = '';
        $length = \strlen($filename);
        for ($i = 0; $i < $length; $i++) {
            $char = $filename[$i];
            $code = \ord($char);
            if ($code >= 0xC0) {
                $fallback .= '_';
                continue;
            }
            if ($code < 32 || $code >= 127 || $char === '"' || $char === '\\' || $char === ';') {
                continue;
            }
            $fallback .= $char;
        }

        $fallback = $fallback !== '' ? $fallback : 'download';
        $encoded = \rawurlencode($filename !== '' ? $filename : 'download');

        return $this->setHeader('Content-Disposition', $type . '; filename="' . $fallback . '"; filename*=UTF-8\'\'' . $encoded);
    }
}
