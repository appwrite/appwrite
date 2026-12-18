<?php

namespace Tests\E2E\Services\GraphQL;

use CURLFile;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Support\Databases\Oracle\Assertions;
use Tests\E2E\Support\Databases\Oracle\Customer;
use Tests\E2E\Support\Databases\Oracle\Fixture;
use Tests\E2E\Support\Databases\Oracle\Join;
use Tests\E2E\Support\Databases\Oracle\Order;
use Tests\E2E\Support\Databases\Oracle\Seed;
use Tests\E2E\Support\Databases\Oracle\Statistic;
use Tests\E2E\Support\Databases\Oracle\Summary;
use Tests\E2E\Traits\InternalTableName;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Image\Canvas;
use Utopia\Image\Format;

trait GraphQLBase
{
    use InternalTableName;
    use Assertions;
    // Databases
    public const string CREATE_DATABASE = 'create_database';
    public const string GET_DATABASES = 'get_databases';
    public const string GET_DATABASE = 'get_database';
    public const string UPDATE_DATABASE = 'update_database';
    public const string DELETE_DATABASE = 'delete_database';

    // Collections
    public const string CREATE_COLLECTION = 'create_collection';
    public const string GET_COLLECTION = 'get_collection';
    public const string GET_COLLECTIONS = 'list_collections';
    public const string UPDATE_COLLECTION = 'update_collection';
    public const string DELETE_COLLECTION = 'delete_collection';

    // Grid databases
    public const string TABLESDB_CREATE_DATABASE = 'tablesdb_create_database';
    public const string TABLESDB_GET_DATABASES = 'tablesdb_get_databases';
    public const string TABLESDB_GET_DATABASE = 'tablesdb_get_database';
    public const string TABLESDB_UPDATE_DATABASE = 'tablesdb_update_database';
    public const string TABLESDB_DELETE_DATABASE = 'tablesdb_delete_database';

    // Grid tables
    public const string CREATE_TABLE = 'create_table';
    public const string GET_TABLE = 'get_table';
    public const string GET_TABLES = 'list_tables';
    public const string UPDATE_TABLE = 'update_table';
    public const string DELETE_TABLE = 'delete_table';

    // Attributes
    public const string CREATE_STRING_ATTRIBUTE = 'create_string_attribute';
    public const string CREATE_INTEGER_ATTRIBUTE = 'create_integer_attribute';
    public const string CREATE_FLOAT_ATTRIBUTE = 'create_float_attribute';
    public const string CREATE_BOOLEAN_ATTRIBUTE = 'create_boolean_attribute';
    public const string CREATE_URL_ATTRIBUTE = 'create_url_attribute';
    public const string CREATE_EMAIL_ATTRIBUTE = 'create_email_attribute';
    public const string CREATE_IP_ATTRIBUTE = 'create_ip_attribute';
    public const string CREATE_ENUM_ATTRIBUTE = 'create_enum_attribute';
    public const string CREATE_DATETIME_ATTRIBUTE = 'create_datetime_attribute';

    public const string CREATE_RELATIONSHIP_ATTRIBUTE = 'create_relationship_attribute';
    public const string UPDATE_STRING_ATTRIBUTE = 'update_string_attribute';
    public const string UPDATE_INTEGER_ATTRIBUTE = 'update_integer_attribute';
    public const string UPDATE_FLOAT_ATTRIBUTE = 'update_float_attribute';
    public const string UPDATE_BOOLEAN_ATTRIBUTE = 'update_boolean_attribute';
    public const string UPDATE_URL_ATTRIBUTE = 'update_url_attribute';
    public const string UPDATE_EMAIL_ATTRIBUTE = 'update_email_attribute';
    public const string UPDATE_IP_ATTRIBUTE = 'update_ip_attribute';
    public const string UPDATE_ENUM_ATTRIBUTE = 'update_enum_attribute';
    public const string UPDATE_DATETIME_ATTRIBUTE = 'update_datetime_attribute';

    public const string UPDATE_RELATIONSHIP_ATTRIBUTE = 'update_relationship_attribute';
    public const string GET_ATTRIBUTES = 'get_attributes';
    public const string GET_ATTRIBUTE = 'get_attribute';
    public const string DELETE_ATTRIBUTE = 'delete_attribute';

    // TablesDB columns
    public const string CREATE_STRING_COLUMN = 'create_string_column';
    public const string CREATE_INTEGER_COLUMN = 'create_integer_column';
    public const string CREATE_FLOAT_COLUMN = 'create_float_column';
    public const string CREATE_BOOLEAN_COLUMN = 'create_boolean_column';
    public const string CREATE_URL_COLUMN = 'create_url_column';
    public const string CREATE_EMAIL_COLUMN = 'create_email_column';
    public const string CREATE_IP_COLUMN = 'create_ip_column';
    public const string CREATE_ENUM_COLUMN = 'create_enum_column';
    public const string CREATE_DATETIME_COLUMN = 'create_datetime_column';
    public const string CREATE_POINT_COLUMN = 'create_point_column';
    public const string CREATE_LINE_COLUMN = 'create_line_column';
    public const string CREATE_POLYGON_COLUMN = 'create_polygon_column';

    public const string CREATE_RELATIONSHIP_COLUMN = 'create_relationship_column';
    public const string UPDATE_STRING_COLUMN = 'update_string_column';
    public const string UPDATE_INTEGER_COLUMN = 'update_integer_column';
    public const string UPDATE_FLOAT_COLUMN = 'update_float_column';
    public const string UPDATE_BOOLEAN_COLUMN = 'update_boolean_column';
    public const string UPDATE_URL_COLUMN = 'update_url_column';
    public const string UPDATE_EMAIL_COLUMN = 'update_email_column';
    public const string UPDATE_IP_COLUMN = 'update_ip_column';
    public const string UPDATE_ENUM_COLUMN = 'update_enum_column';
    public const string UPDATE_DATETIME_COLUMN = 'update_datetime_column';
    public const string UPDATE_POINT_COLUMN = 'update_point_column';
    public const string UPDATE_LINE_COLUMN = 'update_line_column';
    public const string UPDATE_POLYGON_COLUMN = 'update_polygon_column';

    public const string UPDATE_RELATIONSHIP_COLUMN = 'update_relationship_column';
    public const string GET_COLUMNS = 'get_columns';
    public const string GET_COLUMN = 'get_column';
    public const string DELETE_COLUMN = 'delete_column';

    // Attribute Indexes
    public const string CREATE_INDEX = 'create_attribute_index';
    public const string GET_INDEXES = 'get_attribute_indexes';
    public const string GET_INDEX = 'get_attribute_index';
    public const string DELETE_INDEX = 'delete_attribute_index';

    // Grid column indexes
    public const string CREATE_COLUMN_INDEX = 'create_column_index';
    public const string GET_COLUMN_INDEXES = 'get_column_indexes';
    public const string GET_COLUMN_INDEX = 'get_column_index';
    public const string DELETE_COLUMN_INDEX = 'delete_column_index';

    // Documents
    public const string CREATE_DOCUMENT = 'create_document_rest';
    public const string GET_DOCUMENTS = 'list_documents';
    public const string GET_DOCUMENT = 'get_document';
    public const string UPDATE_DOCUMENT = 'update_document';
    public const string UPSERT_DOCUMENT  = 'upsert_document';
    public const string DELETE_DOCUMENT = 'delete_document';

    // Documents - Bulk APIs
    public const string CREATE_DOCUMENTS = 'create_documents_rest';
    public const string UPDATE_DOCUMENTS = 'update_documents';
    public const string UPSERT_DOCUMENTS = 'upsert_documents';
    public const string DELETE_DOCUMENTS = 'delete_documents';

    // Grid rows
    public const string CREATE_ROW = 'create_row_rest';
    public const string GET_ROWS = 'list_rows';
    public const string GET_ROW = 'get_row';
    public const string UPDATE_ROW = 'update_row';
    public const string UPSERT_ROW  = 'upsert_row';
    public const string DELETE_ROW = 'delete_row';

    // Grid rows - Bulk APIs
    public const string CREATE_ROWS = 'create_rows_rest';
    public const string UPDATE_ROWS = 'update_rows';
    public const string UPSERT_ROWS = 'upsert_rows';
    public const string DELETE_ROWS = 'delete_rows';

    // Custom Entities
    public const string CREATE_CUSTOM_ENTITY = 'create_custom_entity';
    public const string GET_CUSTOM_ENTITIES = 'get_custom_entities';
    public const string GET_CUSTOM_ENTITY = 'get_custom_entity';
    public const string UPDATE_CUSTOM_ENTITY = 'update_custom_entity';
    public const string DELETE_CUSTOM_ENTITY = 'delete_custom_entity';

    // Account
    public const string CREATE_ACCOUNT = 'create_account';
    public const string CREATE_ACCOUNT_SESSION = 'create_account_session';
    public const string CREATE_ANONYMOUS_SESSION = 'create_anonymous_session';
    public const string CREATE_ACCOUNT_JWT = 'create_account_jwt';
    public const string CREATE_MAGIC_URL = 'create_magic_url';
    public const string CREATE_PASSWORD_RECOVERY = 'create_password_recovery';
    public const string CREATE_EMAIL_VERIFICATION = 'create_email_verification';
    public const string CREATE_PHONE_VERIFICATION = 'create_phone_verification';
    public const string GET_ACCOUNT = 'get_account';
    public const string GET_ACCOUNT_SESSION = 'get_account_session';
    public const string GET_ACCOUNT_SESSIONS = 'get_account_sessions';
    public const string GET_ACCOUNT_PREFS = 'get_account_preferences';
    public const string UPDATE_ACCOUNT_NAME = 'update_account_name';
    public const string UPDATE_ACCOUNT_EMAIL = 'update_account_email';
    public const string UPDATE_ACCOUNT_PASSWORD = 'update_account_password';
    public const string UPDATE_ACCOUNT_PREFS = 'update_account_prefs';
    public const string UPDATE_ACCOUNT_PHONE = 'update_account_phone';
    public const string UPDATE_ACCOUNT_STATUS = 'update_account_status';
    public const string UPDATE_MAGIC_URL = 'confirm_magic_url';
    public const string UPDATE_PASSWORD_RECOVERY = 'confirm_password_recovery';
    public const string UPDATE_EMAIL_VERIFICATION = 'confirm_email_verification';
    public const string UPDATE_PHONE_VERIFICATION = 'confirm_phone_verification';
    public const string DELETE_ACCOUNT_SESSION = 'delete_account_session';
    public const string DELETE_ACCOUNT_SESSIONS = 'delete_account_sessions';

    // Users
    public const string CREATE_USER = 'create_user';
    public const string GET_USER = 'get_user';
    public const string GET_USERS = 'list_user';
    public const string GET_USER_PREFERENCES = 'get_user_preferences';
    public const string GET_USER_SESSIONS = 'get_user_sessions';
    public const string GET_USER_MEMBERSHIPS = 'get_user_memberships';
    public const string UPDATE_USER_STATUS = 'update_user_status';
    public const string UPDATE_USER_NAME = 'update_user_name';
    public const string UPDATE_USER_EMAIL = 'update_user_email';
    public const string UPDATE_USER_EMAIL_VERIFICATION = 'update_email_verification';
    public const string UPDATE_USER_PHONE_VERIFICATION = 'update_phone_verification';
    public const string UPDATE_USER_PASSWORD = 'update_user_password';
    public const string UPDATE_USER_PHONE = 'update_user_phone';
    public const string UPDATE_USER_PREFS = 'update_user_prefs';
    public const string DELETE_USER_SESSIONS = 'delete_user_sessions';
    public const string DELETE_USER_SESSION = 'delete_user_session';
    public const string DELETE_USER = 'delete_user';
    public const string CREATE_USER_TARGET = 'create_user_target';
    public const string LIST_USER_TARGETS = 'list_user_targets';
    public const string GET_USER_TARGET = 'get_user_target';
    public const string UPDATE_USER_TARGET = 'update_user_target';
    public const string DELETE_USER_TARGET = 'delete_user_target';

    // Teams
    public const string GET_TEAM = 'get_team';
    public const string GET_TEAM_PREFERENCES = 'get_team_preferences';
    public const string GET_TEAMS = 'list_teams';
    public const string CREATE_TEAM = 'create_team';
    public const string UPDATE_TEAM_NAME = 'update_team_name';
    public const string UPDATE_TEAM_PREFERENCES = 'update_team_preferences';

    public const string DELETE_TEAM = 'delete_team';
    public const string GET_TEAM_MEMBERSHIP = 'get_team_membership';
    public const string GET_TEAM_MEMBERSHIPS = 'list_team_memberships';
    public const string CREATE_TEAM_MEMBERSHIP = 'create_team_membership';
    public const string UPDATE_TEAM_MEMBERSHIP = 'update_team_membership';
    public const string UPDATE_TEAM_MEMBERSHIP_STATUS = 'update_membership_status';
    public const string DELETE_TEAM_MEMBERSHIP = 'delete_team_membership';

    // Functions
    public const string CREATE_FUNCTION = 'create_function';
    public const string GET_FUNCTIONS = 'list_functions';
    public const string GET_FUNCTION = 'get_function';
    public const string GET_RUNTIMES = 'list_runtimes';
    public const string UPDATE_FUNCTION = 'update_function';
    public const string DELETE_FUNCTION = 'delete_function';
    // Variables
    public const string CREATE_VARIABLE = 'create_variable';
    public const string GET_VARIABLES = 'list_variables';
    public const string GET_VARIABLE = 'get_variable';
    public const string UPDATE_VARIABLE = 'update_variable';
    public const string DELETE_VARIABLE = 'delete_variable';

    //Deployments
    public const string CREATE_DEPLOYMENT = 'create_deployment';
    public const string GET_DEPLOYMENTS = 'list_deployments';
    public const string GET_DEPLOYMENT = 'get_deployment';
    public const string UPDATE_DEPLOYMENT = 'update_deployment';
    public const string DELETE_DEPLOYMENT = 'delete_deployment';
    // Executions
    public const string GET_EXECUTIONS = 'list_executions';
    public const string GET_EXECUTION = 'get_execution';
    public const string CREATE_EXECUTION = 'create_execution';
    public const string DELETE_EXECUTION = 'delete_execution';
    public const string RETRY_BUILD = 'retry_build';

    // Buckets
    public const string CREATE_BUCKET = 'create_bucket';
    public const string GET_BUCKETS = 'list_buckets';
    public const string GET_BUCKET = 'get_bucket';
    public const string UPDATE_BUCKET = 'update_bucket';
    public const string DELETE_BUCKET = 'delete_bucket';
    // Files
    public const string CREATE_FILE = 'create_file';
    public const string GET_FILES = 'list_files';
    public const string GET_FILE = 'get_file';
    public const string GET_FILE_PREVIEW = 'get_file_preview';
    public const string GET_FILE_DOWNLOAD = 'get_file_download';
    public const string GET_FILE_VIEW = 'get_file_view';
    public const string UPDATE_FILE = 'update_file';
    public const string DELETE_FILE = 'delete_file';

    // Localization
    public const string GET_LOCALE = 'get_locale';
    public const string LIST_COUNTRIES = 'list_countries';
    public const string LIST_EU_COUNTRIES = 'list_eu_countries';
    public const string LIST_COUNTRY_PHONE_CODES = 'list_country_phone_codes';
    public const string LIST_CONTINENTS = 'list_continents';
    public const string LIST_CURRENCIES = 'list_currencies';
    public const string LIST_LANGUAGES = 'list_languages';

    // Avatars
    public const string GET_CREDIT_CARD_ICON = 'get_credit_card_icon';
    public const string GET_BROWSER_ICON = 'get_browser_icon';
    public const string GET_COUNTRY_FLAG = 'get_country_flag';
    public const string GET_IMAGE_FROM_URL = 'get_image_from_url';
    public const string GET_FAVICON = 'get_favicon';
    public const string GET_QRCODE = 'get_qrcode';
    public const string GET_USER_INITIALS = 'get_user_initials';
    public const string GET_SCREENSHOT = 'get_screenshot';

    // Providers
    public const string CREATE_MAILGUN_PROVIDER = 'create_mailgun_provider';
    public const string CREATE_SENDGRID_PROVIDER = 'create_sendgrid_provider';
    public const string CREATE_RESEND_PROVIDER = 'create_resend_provider';
    public const string CREATE_SMTP_PROVIDER = 'create_smtp_provider';
    public const string CREATE_TWILIO_PROVIDER = 'create_twilio_provider';
    public const string CREATE_TELESIGN_PROVIDER = 'create_telesign_provider';
    public const string CREATE_TEXTMAGIC_PROVIDER = 'create_textmagic_provider';
    public const string CREATE_MSG91_PROVIDER = 'create_msg91_provider';
    public const string CREATE_VONAGE_PROVIDER = 'create_vonage_provider';
    public const string CREATE_FCM_PROVIDER = 'create_fcm_provider';
    public const string CREATE_APNS_PROVIDER = 'create_apns_provider';
    public const string LIST_PROVIDERS = 'list_providers';
    public const string GET_PROVIDER = 'get_provider';
    public const string UPDATE_MAILGUN_PROVIDER = 'update_mailgun_provider';
    public const string UPDATE_SENDGRID_PROVIDER = 'update_sendgrid_provider';
    public const string UPDATE_RESEND_PROVIDER = 'update_resend_provider';
    public const string UPDATE_SMTP_PROVIDER = 'update_smtp_provider';
    public const string UPDATE_TWILIO_PROVIDER = 'update_twilio_provider';
    public const string UPDATE_TELESIGN_PROVIDER = 'update_telesign_provider';
    public const string UPDATE_TEXTMAGIC_PROVIDER = 'update_textmagic_provider';
    public const string UPDATE_MSG91_PROVIDER = 'update_msg91_provider';
    public const string UPDATE_VONAGE_PROVIDER = 'update_vonage_provider';
    public const string UPDATE_FCM_PROVIDER = 'update_fcm_provider';
    public const string UPDATE_APNS_PROVIDER = 'update_apns_provider';
    public const string DELETE_PROVIDER = 'delete_provider';

    // Topics
    public const string CREATE_TOPIC = 'create_topic';
    public const string LIST_TOPICS = 'list_topics';
    public const string GET_TOPIC = 'get_topic';
    public const string UPDATE_TOPIC = 'update_topic';
    public const string DELETE_TOPIC = 'delete_topic';

    // Subscriptions
    public const string CREATE_SUBSCRIBER = 'create_subscriber';
    public const string LIST_SUBSCRIBERS = 'list_subscribers';
    public const string GET_SUBSCRIBER = 'get_subscriber';
    public const string DELETE_SUBSCRIBER = 'delete_subscriber';

    // Messages
    public const string CREATE_EMAIL = 'create_email';
    public const string CREATE_SMS = 'create_sms';
    public const string CREATE_PUSH_NOTIFICATION = 'create_push_notification';
    public const string LIST_MESSAGES = 'list_messages';
    public const string GET_MESSAGE = 'get_message';

    public const string UPDATE_EMAIL = 'update_email';
    public const string UPDATE_SMS = 'update_sms';
    public const string UPDATE_PUSH_NOTIFICATION = 'update_push_notification';

    // Complex queries
    public const string COMPLEX_QUERY_TABLE = 'complex_query_table';
    public const string COMPLEX_QUERY_COLLECTION = 'complex_query_collection';

    // Attribute Fragments
    public const string FRAGMENT_ATTRIBUTES = '
        fragment attributeProperties on Attributes {
            ... on AttributeString {
                key
                required
                array
                status
                default
                size
            }
            ... on AttributeInteger {
                key
                required
                array
                status
                intDefault: default
                intMin: min
                intMax: max
            }
            ... on AttributeFloat {
                key
                required
                array
                status
                floatDefault: default
                floatMin: min
                floatMax: max
            }
            ... on AttributeBoolean {
                key
                required
                array
                status
                boolDefault:default
            }
            ... on AttributeUrl {
                key
                required
                array
                status
                default
            }
            ... on AttributeEmail {
                key
                required
                array
                status
                default
            }
            ... on AttributeIp {
                key
                required
                array
                status
                default
            }
            ... on AttributeEnum {
                key
                required
                array
                status
                default
                elements
            }
            ... on AttributeDatetime {
                key
                required
                array
                status
                default
            }
        }
    ';

    // Column Fragments
    public const string FRAGMENT_COLUMNS = '
        fragment columnProperties on Columns {
            ... on ColumnString {
                key
                required
                array
                status
                default
                size
            }
            ... on ColumnInteger {
                key
                required
                array
                status
                intDefault: default
                intMin: min
                intMax: max
            }
            ... on ColumnFloat {
                key
                required
                array
                status
                floatDefault: default
                floatMin: min
                floatMax: max
            }
            ... on ColumnBoolean {
                key
                required
                array
                status
                boolDefault: default
            }
            ... on ColumnUrl {
                key
                required
                array
                status
                default
            }
            ... on ColumnEmail {
                key
                required
                array
                status
                default
            }
            ... on ColumnIp {
                key
                required
                array
                status
                default
            }
            ... on ColumnEnum {
                key
                required
                array
                status
                default
                elements
            }
            ... on ColumnDatetime {
                key
                required
                array
                status
                default
            }
        }
    ';

    public const string FRAGMENT_HASH_OPTIONS = '
        fragment options on HashOptions {
            ... on AlgoArgon2 {
                memoryCost
                timeCost
                threads
            }
            ... on AlgoScrypt {
                costCpu
                costMemory
                costParallel
                length
            }
            ... on AlgoScryptModified {
                salt
                saltSeparator
                signerKey
            }
        }
    ';

    protected function assertFilePreviewResponse(array $file): void
    {
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertEquals('image/png', $file['headers']['content-type']);
        $this->assertNotEmpty($file['body']);

        $dimensions = \getimagesizefromstring($file['body']);

        $this->assertNotEmpty((new Canvas($file['body']))->encode(Format::Png));
        $this->assertIsArray($dimensions);
        $this->assertSame(100, $dimensions[0]);
        $this->assertSame(100, $dimensions[1]);
    }

    public function getQuery(string $name): string
    {
        switch ($name) {
            case self::CREATE_DATABASE:
                return 'mutation createDatabase($databaseId: String!, $name: String!) {
                    databasesCreate(databaseId: $databaseId, name: $name) {
                        _id
                        name
                    }
                }';
            case self::GET_DATABASES:
                return 'query listDatabases {
                    databasesList {
                        total
                        databases {
                            _id
                            name
                        }
                    }
                }';
            case self::GET_DATABASE:
                return 'query getDatabase($databaseId: String!) {
                    databasesGet(databaseId: $databaseId) {
                        _id
                        name
                    }
                }';
            case self::UPDATE_DATABASE:
                return 'mutation updateDatabase($databaseId: String!, $name: String!) {
                    databasesUpdate(databaseId: $databaseId, name: $name) {
                        _id
                        name
                    }
                }';
            case self::DELETE_DATABASE:
                return 'mutation deleteDatabase($databaseId: String!) {
                    databasesDelete(databaseId: $databaseId) {
                        status
                    }
                }';
            case self::TABLESDB_CREATE_DATABASE:
                return 'mutation tablesDBCreate($databaseId: String!, $name: String!) {
                    tablesDBCreate(databaseId: $databaseId, name: $name) {
                        _id
                        name
                    }
                }';
            case self::TABLESDB_GET_DATABASES:
                return 'query tablesDBList {
                    tablesDBList {
                        total
                        databases {
                            _id
                            name
                        }
                    }
                }';
            case self::TABLESDB_GET_DATABASE:
                return 'query tablesDBGet($databaseId: String!) {
                    tablesDBGet(databaseId: $databaseId) {
                        _id
                        name
                    }
                }';
            case self::TABLESDB_UPDATE_DATABASE:
                return 'mutation tablesDBUpdate($databaseId: String!, $name: String!) {
                    tablesDBUpdate(databaseId: $databaseId, name: $name) {
                        _id
                        name
                    }
                }';
            case self::TABLESDB_DELETE_DATABASE:
                return 'mutation tablesDBDelete($databaseId: String!) {
                    tablesDBDelete(databaseId: $databaseId) {
                        status
                    }
                }';
            case self::GET_COLLECTION:
                return 'query getCollection($databaseId: String!, $collectionId: String!) {
                    databasesGetCollection(databaseId: $databaseId, collectionId: $collectionId) {
                        _id
                        _permissions
                        documentSecurity
                        name
                    }
                }';
            case self::GET_COLLECTIONS:
                return 'query listCollections($databaseId: String!) {
                    databasesListCollections(databaseId: $databaseId) {
                        total
                        collections {
                            _id
                            _permissions
                            documentSecurity
                            name
                        }
                    }
                }';
            case self::CREATE_COLLECTION:
                return 'mutation createCollection($databaseId: String!, $collectionId: String!, $name: String!, $documentSecurity: Boolean!, $permissions: [String!]!) {
                    databasesCreateCollection(databaseId: $databaseId, collectionId: $collectionId, name: $name, documentSecurity: $documentSecurity, permissions: $permissions) {
                        _id
                        _permissions
                        documentSecurity
                        name
                    }
                }';
            case self::UPDATE_COLLECTION:
                return 'mutation updateCollection($databaseId: String!, $collectionId: String!, $name: String!, $documentSecurity: Boolean!, $permissions: [String!], $enabled: Boolean){
                    databasesUpdateCollection(databaseId: $databaseId, collectionId: $collectionId, name: $name, documentSecurity: $documentSecurity, permissions: $permissions, enabled: $enabled) {
                        _id
                        _permissions
                        documentSecurity
                        name
                    }
                }';
            case self::DELETE_COLLECTION:
                return 'mutation deleteCollection($databaseId: String!, $collectionId: String!){
                    databasesDeleteCollection(databaseId: $databaseId, collectionId: $collectionId) {
                        status
                    }
                }';
            case self::GET_TABLE:
                return 'query tablesDBGetTable($databaseId: String!, $tableId: String!) {
                    tablesDBGetTable(databaseId: $databaseId, tableId: $tableId) {
                        _id
                        _permissions
                        rowSecurity
                        name
                    }
                }';
            case self::GET_TABLES:
                return 'query tablesDBListTables($databaseId: String!) {
                    tablesDBListTables(databaseId: $databaseId) {
                        total
                        tables {
                            _id
                            _permissions
                            rowSecurity
                            name
                        }
                    }
                }';
            case self::CREATE_TABLE:
                return 'mutation tablesDBCreateTable($databaseId: String!, $tableId: String!, $name: String!, $rowSecurity: Boolean!, $permissions: [String!]!) {
                    tablesDBCreateTable(databaseId: $databaseId, tableId: $tableId, name: $name, rowSecurity: $rowSecurity, permissions: $permissions) {
                        _id
                        _permissions
                        rowSecurity
                        name
                    }
                }';
            case self::UPDATE_TABLE:
                return 'mutation tablesDBUpdateTable($databaseId: String!, $tableId: String!, $name: String!, $rowSecurity: Boolean!, $permissions: [String!], $enabled: Boolean) {
                    tablesDBUpdateTable(databaseId: $databaseId, tableId: $tableId, name: $name, rowSecurity: $rowSecurity, permissions: $permissions, enabled: $enabled) {
                        _id
                        _permissions
                        rowSecurity
                        name
                    }
                }';
            case self::DELETE_TABLE:
                return 'mutation tablesDBDeleteTable($databaseId: String!, $tableId: String!) {
                    tablesDBDeleteTable(databaseId: $databaseId, tableId: $tableId) {
                        status
                    }
                }';
            case self::CREATE_STRING_ATTRIBUTE:
                return 'mutation createStringAttribute($databaseId: String!, $collectionId: String!, $key: String!, $size: Int!, $required: Boolean!, $default: String, $array: Boolean){
                    databasesCreateStringAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, size: $size, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_INTEGER_ATTRIBUTE:
                return 'mutation createIntegerAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $min: Int, $max: Int, $default: Int, $array: Boolean){
                    databasesCreateIntegerAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, min: $min, max: $max, required: $required, default: $default, array: $array) {
                        key
                        required
                        min
                        max
                        default
                        array
                    }
                }';
            case self::CREATE_FLOAT_ATTRIBUTE:
                return 'mutation createFloatAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $min: Float, $max: Float, $default: Float, $array: Boolean){
                    databasesCreateFloatAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, min: $min, max: $max, required: $required, default: $default, array: $array) {
                        key
                        required
                        min
                        max
                        default
                        array
                    }
                }';
            case self::CREATE_BOOLEAN_ATTRIBUTE:
                return 'mutation createBooleanAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: Boolean, $array: Boolean){
                    databasesCreateBooleanAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_URL_ATTRIBUTE:
                return 'mutation createUrlAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    databasesCreateUrlAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_EMAIL_ATTRIBUTE:
                return 'mutation createEmailAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    databasesCreateEmailAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_IP_ATTRIBUTE:
                return 'mutation createIpAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    databasesCreateIpAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_ENUM_ATTRIBUTE:
                return 'mutation createEnumAttribute($databaseId: String!, $collectionId: String!, $key: String!, $elements: [String!]!, $required: Boolean!, $default: String, $array: Boolean){
                    databasesCreateEnumAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, elements: $elements, required: $required, default: $default, array: $array) {
                        key
                        elements
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_DATETIME_ATTRIBUTE:
                return 'mutation createDatetimeAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    databasesCreateDatetimeAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_RELATIONSHIP_ATTRIBUTE:
                return 'mutation createRelationshipAttribute($databaseId: String!, $collectionId: String!, $relatedCollectionId: String!, $type: String!, $twoWay: Boolean, $key: String, $twoWayKey: String, $onDelete: String){
                    databasesCreateRelationshipAttribute(databaseId: $databaseId, collectionId: $collectionId, relatedCollectionId: $relatedCollectionId, type: $type, twoWay: $twoWay, key: $key, twoWayKey: $twoWayKey, onDelete: $onDelete) {
                        relatedCollection
                        relationType
                        twoWay
                        key
                        twoWayKey
                        onDelete
                    }
                }';
            case self::UPDATE_STRING_ATTRIBUTE:
                return 'mutation updateStringAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String){
                        databasesUpdateStringAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default) {
                            required
                            default
                        }
                    }';
            case self::UPDATE_INTEGER_ATTRIBUTE:
                return 'mutation updateIntegerAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $min: Int!, $max: Int!, $default: Int){
                        databasesUpdateIntegerAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, min: $min, max: $max, default: $default) {
                            required
                            min
                            max
                            default
                        }
                    }';
            case self::UPDATE_FLOAT_ATTRIBUTE:
                return 'mutation updateFloatAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $min: Float!, $max: Float!, $default: Float){
                        databasesUpdateFloatAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, min: $min, max: $max, required: $required, default: $default) {
                            required
                            min
                            max
                            default
                        }
                    }';
            case self::UPDATE_BOOLEAN_ATTRIBUTE:
                return 'mutation updateBooleanAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: Boolean){
                        databasesUpdateBooleanAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default) {
                            required
                            default
                        }
                    }';
            case self::UPDATE_URL_ATTRIBUTE:
                return 'mutation updateUrlAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String){
                        databasesUpdateUrlAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default) {
                            required
                            default
                        }
                    }';
            case self::UPDATE_EMAIL_ATTRIBUTE:
                return 'mutation updateEmailAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String){
                        databasesUpdateEmailAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default) {
                            required
                            default
                        }
                    }';
            case self::UPDATE_IP_ATTRIBUTE:
                return 'mutation updateIpAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String){
                        databasesUpdateIpAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default) {
                            required
                            default
                        }
                    }';
            case self::UPDATE_ENUM_ATTRIBUTE:
                return 'mutation updateEnumAttribute($databaseId: String!, $collectionId: String!, $key: String!, $elements: [String!]!, $required: Boolean!, $default: String){
                        databasesUpdateEnumAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, elements: $elements, required: $required, default: $default) {
                            elements
                            required
                            default
                        }
                    }';
            case self::UPDATE_DATETIME_ATTRIBUTE:
                return 'mutation updateDatetimeAttribute($databaseId: String!, $collectionId: String!, $key: String!, $required: Boolean!, $default: String){
                        databasesUpdateDatetimeAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, required: $required, default: $default) {
                            required
                            default
                        }
                    }';
            case self::UPDATE_RELATIONSHIP_ATTRIBUTE:
                return 'mutation updateRelationshipAttribute($databaseId: String!, $collectionId: String!, $key: String!, $onDelete: String){
                        databasesUpdateRelationshipAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key, onDelete: $onDelete) {
                            relatedCollection
                            relationType
                            twoWay
                            key
                            twoWayKey
                            onDelete
                        }
                    }';
            case self::CREATE_STRING_COLUMN:
                return 'mutation createStringColumn($databaseId: String!, $tableId: String!, $key: String!, $size: Int!, $required: Boolean!, $default: String, $array: Boolean){
                    tablesDBCreateStringColumn(databaseId: $databaseId, tableId: $tableId, key: $key, size: $size, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_INTEGER_COLUMN:
                return 'mutation createIntegerColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $min: Int, $max: Int, $default: Int, $array: Boolean){
                    tablesDBCreateIntegerColumn(databaseId: $databaseId, tableId: $tableId, key: $key, min: $min, max: $max, required: $required, default: $default, array: $array) {
                        key
                        required
                        min
                        max
                        default
                        array
                    }
                }';
            case self::CREATE_FLOAT_COLUMN:
                return 'mutation createFloatColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $min: Float, $max: Float, $default: Float, $array: Boolean){
                    tablesDBCreateFloatColumn(databaseId: $databaseId, tableId: $tableId, key: $key, min: $min, max: $max, required: $required, default: $default, array: $array) {
                        key
                        required
                        min
                        max
                        default
                        array
                    }
                }';
            case self::CREATE_BOOLEAN_COLUMN:
                return 'mutation createBooleanColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: Boolean, $array: Boolean){
                    tablesDBCreateBooleanColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_URL_COLUMN:
                return 'mutation createUrlColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    tablesDBCreateUrlColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_EMAIL_COLUMN:
                return 'mutation createEmailColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    tablesDBCreateEmailColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_IP_COLUMN:
                return 'mutation createIpColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    tablesDBCreateIpColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_ENUM_COLUMN:
                return 'mutation createEnumColumn($databaseId: String!, $tableId: String!, $key: String!, $elements: [String!]!, $required: Boolean!, $default: String, $array: Boolean){
                    tablesDBCreateEnumColumn(databaseId: $databaseId, tableId: $tableId, key: $key, elements: $elements, required: $required, default: $default, array: $array) {
                        key
                        elements
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_DATETIME_COLUMN:
                return 'mutation createDatetimeColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String, $array: Boolean){
                    tablesDBCreateDatetimeColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default, array: $array) {
                        key
                        required
                        default
                        array
                    }
                }';
            case self::CREATE_POINT_COLUMN:
                return 'mutation createPointColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $array: Boolean){
                    tablesDBCreatePointColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, array: $array) {
                        key
                        required
                        array
                        status
                    }
                }';

            case self::CREATE_LINE_COLUMN:
                return 'mutation createLineColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $array: Boolean){
                    tablesDBCreateLineColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, array: $array) {
                        key
                        required
                        array
                        status
                    }
                }';

            case self::CREATE_POLYGON_COLUMN:
                return 'mutation createPolygonColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $array: Boolean){
                    tablesDBCreatePolygonColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, array: $array) {
                        key
                        required
                        array
                        status
                    }
                }';
            case self::CREATE_RELATIONSHIP_COLUMN:
                return 'mutation createRelationshipColumn($databaseId: String!, $tableId: String!, $relatedTableId: String!, $type: String!, $twoWay: Boolean, $key: String, $twoWayKey: String, $onDelete: String){
                    tablesDBCreateRelationshipColumn(databaseId: $databaseId, tableId: $tableId, relatedTableId: $relatedTableId, type: $type, twoWay: $twoWay, key: $key, twoWayKey: $twoWayKey, onDelete: $onDelete) {
                        relatedTable
                        relationType
                        twoWay
                        key
                        twoWayKey
                        onDelete
                    }
                }';
            case self::UPDATE_STRING_COLUMN:
                return 'mutation updateStringColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String){
                    tablesDBUpdateStringColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default) {
                        required
                        default
                    }
                }';
            case self::UPDATE_INTEGER_COLUMN:
                return 'mutation updateIntegerColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $min: Int!, $max: Int!, $default: Int){
                    tablesDBUpdateIntegerColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, min: $min, max: $max, default: $default) {
                        required
                        min
                        max
                        default
                    }
                }';
            case self::UPDATE_FLOAT_COLUMN:
                return 'mutation updateFloatColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $min: Float!, $max: Float!, $default: Float){
                    tablesDBUpdateFloatColumn(databaseId: $databaseId, tableId: $tableId, key: $key, min: $min, max: $max, required: $required, default: $default) {
                        required
                        min
                        max
                        default
                    }
                }';
            case self::UPDATE_BOOLEAN_COLUMN:
                return 'mutation updateBooleanColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: Boolean){
                    tablesDBUpdateBooleanColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default) {
                        required
                        default
                    }
                }';
            case self::UPDATE_URL_COLUMN:
                return 'mutation updateUrlColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String){
                    tablesDBUpdateUrlColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default) {
                        required
                        default
                    }
                }';
            case self::UPDATE_EMAIL_COLUMN:
                return 'mutation updateEmailColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String){
                    tablesDBUpdateEmailColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default) {
                        required
                        default
                    }
                }';
            case self::UPDATE_IP_COLUMN:
                return 'mutation updateIpColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String){
                    tablesDBUpdateIpColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default) {
                        required
                        default
                    }
                }';
            case self::UPDATE_ENUM_COLUMN:
                return 'mutation updateEnumColumn($databaseId: String!, $tableId: String!, $key: String!, $elements: [String!]!, $required: Boolean!, $default: String){
                    tablesDBUpdateEnumColumn(databaseId: $databaseId, tableId: $tableId, key: $key, elements: $elements, required: $required, default: $default) {
                        elements
                        required
                        default
                    }
                }';
            case self::UPDATE_DATETIME_COLUMN:
                return 'mutation updateDatetimeColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!, $default: String){
                    tablesDBUpdateDatetimeColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required, default: $default) {
                        required
                        default
                    }
                }';
            case self::UPDATE_POINT_COLUMN:
                return 'mutation updatePointColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!){
                    tablesDBUpdatePointColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required) {
                        required
                    }
                }';

            case self::UPDATE_LINE_COLUMN:
                return 'mutation updateLineColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!){
                    tablesDBUpdateLineColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required) {
                        required
                    }
                }';

            case self::UPDATE_POLYGON_COLUMN:
                return 'mutation updatePolygonColumn($databaseId: String!, $tableId: String!, $key: String!, $required: Boolean!){
                    tablesDBUpdatePolygonColumn(databaseId: $databaseId, tableId: $tableId, key: $key, required: $required) {
                        required
                    }
                }';

            case self::UPDATE_RELATIONSHIP_COLUMN:
                return 'mutation updateRelationshipColumn($databaseId: String!, $tableId: String!, $key: String!, $onDelete: String){
                    tablesDBUpdateRelationshipColumn(databaseId: $databaseId, tableId: $tableId, key: $key, onDelete: $onDelete) {
                        relatedTable
                        relationType
                        twoWay
                        key
                        twoWayKey
                        onDelete
                    }
                }';
            case self::CREATE_INDEX:
                return 'mutation createIndex($databaseId: String!, $collectionId: String!, $key: String!, $type: String!, $attributes: [String!]!, $orders: [String!]){
                    databasesCreateIndex(databaseId: $databaseId, collectionId: $collectionId, key: $key, type: $type, attributes: $attributes, orders: $orders) {
                        key
                        type
                        status
                    }
                }';
            case self::GET_INDEXES:
                return 'query listIndexes($databaseId: String!, $collectionId: String!) {
                    databasesListIndexes(databaseId: $databaseId, collectionId: $collectionId) {
                        total
                        indexes {
                            key
                            type
                            status
                        }
                    }
                }';
            case self::GET_INDEX:
                return 'query getIndex($databaseId: String!, $collectionId: String!, $key: String!) {
                    databasesGetIndex(databaseId: $databaseId, collectionId: $collectionId, key: $key) {
                        key
                        type
                        status
                    }
                }';
            case self::DELETE_INDEX:
                return 'mutation deleteIndex($databaseId: String!, $collectionId: String!, $key: String!) {
                    databasesDeleteIndex(databaseId: $databaseId, collectionId: $collectionId, key: $key) {
                        status
                    }
                }';
            case self::CREATE_COLUMN_INDEX:
                return 'mutation createIndex($databaseId: String!, $tableId: String!, $key: String!, $type: String!, $columns: [String!]!, $orders: [String!]){
                    tablesDBCreateIndex(databaseId: $databaseId, tableId: $tableId, key: $key, type: $type, columns: $columns, orders: $orders) {
                        key
                        type
                        status
                    }
                }';
            case self::GET_COLUMN_INDEXES:
                return 'query listIndexes($databaseId: String!, $tableId: String!) {
                    tablesDBListIndexes(databaseId: $databaseId, tableId: $tableId) {
                        total
                        indexes {
                            key
                            type
                            status
                        }
                    }
                }';
            case self::GET_COLUMN_INDEX:
                return 'query getIndex($databaseId: String!, $tableId: String!, $key: String!) {
                    tablesDBGetIndex(databaseId: $databaseId, tableId: $tableId, key: $key) {
                        key
                        type
                        status
                    }
                }';
            case self::DELETE_COLUMN_INDEX:
                return 'mutation deleteIndex($databaseId: String!, $tableId: String!, $key: String!) {
                    tablesDBDeleteIndex(databaseId: $databaseId, tableId: $tableId, key: $key) {
                        status
                    }
                }';
            case self::GET_ATTRIBUTES:
                return 'query listAttributes($databaseId: String!, $collectionId: String!) {
                    databasesListAttributes(databaseId: $databaseId, collectionId: $collectionId) {
                        total
                        attributes {
                            ...attributeProperties
                        }
                    }
                }' . PHP_EOL . self::FRAGMENT_ATTRIBUTES;
            case self::GET_ATTRIBUTE:
                return 'query getAttribute($databaseId: String!, $collectionId: String!, $key: String!) {
                    databasesGetAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key) {
                        ...attributeProperties
                    }
                }' . PHP_EOL . self::FRAGMENT_ATTRIBUTES;
            case self::DELETE_ATTRIBUTE:
                return 'mutation deleteAttribute($databaseId: String!, $collectionId: String!, $key: String!) {
                    databasesDeleteAttribute(databaseId: $databaseId, collectionId: $collectionId, key: $key) {
                        status
                    }
                }';
            case self::GET_COLUMNS:
                return 'query listColumns($databaseId: String!, $tableId: String!) {
                    tablesDBListColumns(databaseId: $databaseId, tableId: $tableId) {
                        total
                        columns {
                            ...columnProperties
                        }
                    }
                }' . PHP_EOL . self::FRAGMENT_COLUMNS;
            case self::GET_COLUMN:
                return 'query getColumn($databaseId: String!, $tableId: String!, $key: String!) {
                    tablesDBGetColumn(databaseId: $databaseId, tableId: $tableId, key: $key) {
                        ...columnProperties
                    }
                }' . PHP_EOL . self::FRAGMENT_COLUMNS;
            case self::DELETE_COLUMN:
                return 'mutation deleteColumn($databaseId: String!, $tableId: String!, $key: String!) {
                    tablesDBDeleteColumn(databaseId: $databaseId, tableId: $tableId, key: $key) {
                        status
                    }
                }';

            case self::GET_DOCUMENT:
                return 'query getDocument($databaseId: String!, $collectionId: String!, $documentId: String!, $queries: [String!] = []) {
                    databasesGetDocument(databaseId: $databaseId, collectionId: $collectionId, documentId: $documentId, queries: $queries) {
                        _id
                        _collectionId
                        _permissions
                        data
                    }
                }';
            case self::GET_DOCUMENTS:
                return 'query listDocuments($databaseId: String!, $collectionId: String!, $queries: [String!] = []) {
                    databasesListDocuments(databaseId: $databaseId, collectionId: $collectionId, queries: $queries) {
                        total
                        documents {
                            _id
                            _collectionId
                            _permissions
                            data
                        }
                    }
                }';
            case self::CREATE_DOCUMENT:
                return 'mutation createDocument($databaseId: String!, $collectionId: String!, $documentId: String!, $data: Json!, $permissions: [String!]){
                    databasesCreateDocument(databaseId: $databaseId, collectionId: $collectionId, documentId: $documentId, data: $data, permissions: $permissions) {
                        _id
                        _collectionId
                        _permissions
                        data
                    }
                }';
            case self::CREATE_DOCUMENTS:
                return 'mutation createDocuments($databaseId: String!, $collectionId: String!, $documents: [Json!]!) {
                    databasesCreateDocuments(databaseId: $databaseId, collectionId: $collectionId, documents: $documents) {
                        documents {
                            _id
                            _collectionId
                            _permissions
                            data
                        }
                    }
                }';
            case self::CREATE_ROWS:
                return 'mutation createRows($databaseId: String!, $tableId: String!, $rows: [Json!]!) {
                    tablesDBCreateRows(databaseId: $databaseId, tableId: $tableId, rows: $rows) {
                        rows {
                            _id
                            _tableId
                            _permissions
                            data
                        }
                    }
                }';
            case self::GET_ROW:
                return 'query getRow($databaseId: String!, $tableId: String!, $rowId: String!, $queries: [String!] = []) {
                    tablesDBGetRow(databaseId: $databaseId, tableId: $tableId, rowId: $rowId, queries: $queries) {
                        _id
                        _tableId
                        _permissions
                        data
                    }
                }';
            case self::GET_ROWS:
                return 'query listRows($databaseId: String!, $tableId: String!, $queries: [String!] = []) {
                    tablesDBListRows(databaseId: $databaseId, tableId: $tableId, queries: $queries) {
                        total
                        rows {
                            _id
                            _databaseId
                            _tableId
                            _permissions
                            data
                        }
                    }
                }';
            case self::CREATE_ROW:
                return 'mutation createRow($databaseId: String!, $tableId: String!, $rowId: String!, $data: Json!, $permissions: [String!]) {
                    tablesDBCreateRow(databaseId: $databaseId, tableId: $tableId, rowId: $rowId, data: $data, permissions: $permissions) {
                        _id
                        _tableId
                        _permissions
                        data
                    }
                }';
            case self::CREATE_CUSTOM_ENTITY:
                return 'mutation createActor($name: String!, $age: Int!, $alive: Boolean!, $salary: Float, $email: String!, $role: String!, $dob: String!, $ip: String, $url: String){
                    actorsCreate(name: $name, age: $age, alive: $alive, salary: $salary, email: $email, role: $role, dob: $dob, ip: $ip, url: $url) {
                        _id
                        name
                        age
                        alive
                        salary
                        email
                        role
                    }
                }';
            case self::GET_CUSTOM_ENTITIES:
                return 'query getCustomEntities {
                    actorsList {
                        _id
                        name
                        age
                        alive
                        salary
                        email
                        role
                        dob
                        ip
                        url
                    }
                }';
            case self::GET_CUSTOM_ENTITY:
                return 'query getCustomEntity($id: String!) {
                    actorsGet(id: $id) {
                        name
                        age
                        alive
                        salary
                        email
                        role
                        dob
                        ip
                        url
                    }
                }';
            case self::UPDATE_CUSTOM_ENTITY:
                return 'mutation updateCustomEntity($id: String!, $name: String, $age: Int, $alive: Boolean, $salary: Float, $email: String, $role: String, $dob: String, $ip: String, $url: String){
                    actorsUpdate(id: $id, name: $name, age: $age, alive: $alive, salary: $salary, email: $email, role: $role, dob: $dob, ip: $ip, url: $url) {
                        name
                        age
                        alive
                        salary
                        email
                        role
                        dob
                        ip
                        url
                    }
                }';
            case self::DELETE_CUSTOM_ENTITY:
                return 'mutation deleteCustomEntity($id: String!){
                        actorsDelete(id: $id)
                    }';
            case self::UPDATE_DOCUMENT:
                return 'mutation updateDocument($databaseId: String!, $collectionId: String!, $documentId: String!, $data: Json!, $permissions: [String!]){
                    databasesUpdateDocument(databaseId: $databaseId, collectionId: $collectionId, documentId: $documentId, data: $data, permissions: $permissions) {
                        _id
                        _collectionId
                        data
                    }
                }';
            case self::UPSERT_DOCUMENT:
                return 'mutation upsertDocument($databaseId: String!, $collectionId: String!, $documentId: String!, $data: Json!, $permissions: [String!] = []) {
                    databasesUpsertDocument(databaseId: $databaseId, collectionId: $collectionId, documentId: $documentId, data: $data, permissions: $permissions) {
                        _id
                        _databaseId
                        _collectionId
                        data
                    }
                }';
            case self::UPDATE_DOCUMENTS:
                return 'mutation updateDocuments($databaseId: String!, $collectionId: String!, $data: Json!, $queries: [String!]) {
                    databasesUpdateDocuments(databaseId: $databaseId, collectionId: $collectionId, data: $data, queries: $queries) {
                        total
                        documents {
                            _id
                            _databaseId
                            _collectionId
                            _permissions
                            data
                        }
                    }
                }';
            case self::UPSERT_DOCUMENTS:
                return 'mutation upsertDocuments($databaseId: String!, $collectionId: String!, $documents: [Json!]!) {
                    databasesUpsertDocuments(databaseId: $databaseId, collectionId: $collectionId, documents: $documents) {
                        total
                        documents {
                            _id
                            _databaseId
                            _collectionId
                            _permissions
                            data
                        }
                    }
                }';
            case self::DELETE_DOCUMENTS:
                return 'mutation deleteDocuments($databaseId: String!, $collectionId: String!, $queries: [String!] = []) {
                    databasesDeleteDocuments(databaseId: $databaseId, collectionId: $collectionId, queries: $queries) {
                        total
                        documents {
                            _id
                            _databaseId
                            _collectionId
                            data
                        }
                    }
                }';
            case self::DELETE_DOCUMENT:
                return 'mutation deleteDocument($databaseId: String!, $collectionId: String!, $documentId: String!){
                    databasesDeleteDocument(databaseId: $databaseId, collectionId: $collectionId, documentId: $documentId) {
                        status
                    }
                }';
            case self::UPDATE_ROW:
                return 'mutation updateRow($databaseId: String!, $tableId: String!, $rowId: String!, $data: Json!, $permissions: [String!]) {
                    tablesDBUpdateRow(databaseId: $databaseId, tableId: $tableId, rowId: $rowId, data: $data, permissions: $permissions) {
                        _id
                        _tableId
                        data
                    }
                }';
            case self::UPSERT_ROW:
                return 'mutation upsertRow($databaseId: String!, $tableId: String!, $rowId: String!, $data: Json!, $permissions: [String!] = []) {
                    tablesDBUpsertRow(databaseId: $databaseId, tableId: $tableId, rowId: $rowId, data: $data, permissions: $permissions) {
                        _id
                        _databaseId
                        _tableId
                        data
                    }
                }';
            case self::DELETE_ROW:
                return 'mutation deleteRow($databaseId: String!, $tableId: String!, $rowId: String!) {
                    tablesDBDeleteRow(databaseId: $databaseId, tableId: $tableId, rowId: $rowId) {
                        status
                    }
                }';
            case self::UPDATE_ROWS:
                return 'mutation updateRows($databaseId: String!, $tableId: String!, $data: Json!, $queries: [String!]) {
                    tablesDBUpdateRows(databaseId: $databaseId, tableId: $tableId, data: $data, queries: $queries) {
                        total
                        rows {
                            _id
                            _databaseId
                            _tableId
                            _permissions
                            data
                        }
                    }
                }';
            case self::UPSERT_ROWS:
                return 'mutation upsertRows($databaseId: String!, $tableId: String!, $rows: [Json!]!) {
                    tablesDBUpsertRows(databaseId: $databaseId, tableId: $tableId, rows: $rows) {
                        total
                        rows {
                            _id
                            _databaseId
                            _tableId
                            _permissions
                            data
                        }
                    }
                }';
            case self::DELETE_ROWS:
                return 'mutation deleteRows($databaseId: String!, $tableId: String!, $queries: [String!] = []) {
                    tablesDBDeleteRows(databaseId: $databaseId, tableId: $tableId, queries: $queries) {
                        total
                        rows {
                            _id
                            _databaseId
                            _tableId
                            data
                        }
                    }
                }';
            case self::GET_USER:
                return 'query getUser($userId : String!) {
                    usersGet(userId : $userId) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                        hash
                        hashOptions {
                            ...options
                        }
                    }
                }' . PHP_EOL . self::FRAGMENT_HASH_OPTIONS;
            case self::GET_USER_PREFERENCES:
                return 'query getUserPreferences($userId : String!) {
                    usersGetPrefs(userId : $userId) {
                        data
                    }
                }';
            case self::GET_USER_SESSIONS:
                return 'query listUserSessions($userId : String!) {
                    usersListSessions(userId : $userId) {
                        total 
                        sessions {
                            _id
                            userId
                        }
                    }
                }';
            case self::GET_USER_MEMBERSHIPS:
                return 'query listUserMemberships($userId : String!) {
                    usersListMemberships(userId : $userId) {
                        total
                        memberships {
                            _id
                            userId
                            teamId
                        }
                    }
                }';
            case self::GET_USERS:
                return 'query listUsers($queries: [String!], $search: String) {
                    usersList(queries: $queries, search: $search) {
                        total
                        users {
                            _id
                            name
                            registration
                            status
                            email
                            emailVerification
                            targets {
                                providerType
                                identifier
                            }
                        }
                    }
                }';
            case self::CREATE_USER:
                return 'mutation createUser($userId: String!, $email: String!, $password: String!, $name: String){
                    usersCreate(userId: $userId, email: $email, password: $password, name: $name) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                    }
                }';
            case self::UPDATE_USER_STATUS:
                return 'mutation updateUserStatus($userId: String!, $status: Boolean!){
                    usersUpdateStatus(userId: $userId, status: $status) {
                        _id
                        name
                        email
                    }
                }';
            case self::UPDATE_USER_NAME:
                return 'mutation updateUserName($userId: String!, $name: String!){
                    usersUpdateName(userId: $userId, name: $name) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                    }
                }';
            case self::UPDATE_USER_EMAIL:
                return 'mutation updateUserEmail($userId: String!, $email: String!){
                    usersUpdateEmail(userId: $userId, email: $email) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                    }
                }';
            case self::UPDATE_USER_PASSWORD:
                return 'mutation updateUserPassword($userId: String!, $password: String!){
                    usersUpdatePassword(userId: $userId, password: $password) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                    }
                }';
            case self::UPDATE_USER_PHONE:
                return 'mutation updateUserPhone($userId: String!, $number: String!){
                    usersUpdatePhone(userId: $userId, number: $number) {
                        name
                        phone
                        email
                    }
                }';
            case self::UPDATE_USER_PREFS:
                return 'mutation updateUserPrefs($userId: String!, $prefs: Assoc!){
                    usersUpdatePrefs(userId: $userId, prefs: $prefs) {
                        data
                    }
                }';
            case self::UPDATE_USER_EMAIL_VERIFICATION:
                return 'mutation updateUserEmailVerification($userId: String!, $emailVerification: Boolean!){
                    usersUpdateEmailVerification(userId: $userId, emailVerification: $emailVerification) {
                        name
                        email
                    }
                }';
            case self::UPDATE_USER_PHONE_VERIFICATION:
                return 'mutation updateUserPhoneVerification($userId: String!, $phoneVerification: Boolean!){
                    usersUpdatePhoneVerification(userId: $userId, phoneVerification: $phoneVerification) {
                        _id
                        name
                        email
                    }
                }';
            case self::DELETE_USER_SESSIONS:
                return 'mutation deleteUserSessions($userId: String!){
                    usersDeleteSessions(userId: $userId) {
                        status
                    }
                }';
            case self::DELETE_USER_SESSION:
                return 'mutation deleteUserSession($userId: String!, $sessionId: String!){
                    usersDeleteSession(userId: $userId, sessionId: $sessionId) {
                        status
                    }
                }';
            case self::DELETE_USER:
                return 'mutation deleteUser($userId: String!) {
                    usersDelete(userId: $userId) {
                        status
                    }
                }';
            case self::CREATE_USER_TARGET:
                return 'mutation createUserTarget($userId: String!, $targetId: String!, $providerType: String!, $identifier: String! $providerId: String){
                    usersCreateTarget(userId: $userId, targetId: $targetId, providerType: $providerType, identifier: $identifier, providerId: $providerId) {
                        _id
                        userId
                        providerType
                        providerId
                        identifier
                    }
                }';
            case self::LIST_USER_TARGETS:
                return 'query listUserTargets($userId: String!) {
                    usersListTargets(userId: $userId) {
                        total
                        targets {
                            _id
                            userId
                            providerType
                            providerId
                            identifier
                        }
                    }
                }';
            case self::GET_USER_TARGET:
                return 'query getUserTarget($userId: String!, $targetId: String!) {
                    usersGetTarget(userId: $userId, targetId: $targetId) {
                        _id
                        userId
                        providerType
                        providerId
                        identifier
                    }
                }';
            case self::UPDATE_USER_TARGET:
                return 'mutation updateUserTarget($userId: String!, $targetId: String!, $providerId: String, $identifier: String){
                    usersUpdateTarget(userId: $userId, targetId: $targetId, providerId: $providerId, identifier: $identifier) {
                        _id
                        userId
                        providerType
                        providerId
                        identifier
                    }
                }';
            case self::DELETE_USER_TARGET:
                return 'mutation deleteUserTarget($userId: String!, $targetId: String!){
                    usersDeleteTarget(userId: $userId, targetId: $targetId) {
                        status
                    }
                }';
            case self::GET_LOCALE:
                return 'query getLocale {
                    localeGet {
                        ip
                        country
                        continent
                        currency
                    }
                }';
            case self::LIST_COUNTRIES:
                return 'query listCountries {
                    localeListCountries{
                        total
                        countries {
                            name
                            code
                        }
                    }
                }';
            case self::LIST_EU_COUNTRIES:
                return 'query listEuCountries {
                    localeListCountriesEU{
                        total
                        countries {
                            name
                            code
                        }
                    }
                }';
            case self::LIST_COUNTRY_PHONE_CODES:
                return 'query listCountryPhoneCodes {
                    localeListCountriesPhones {
                        total
                        phones {
                            code
                            countryName
                        }
                    }
                }';
            case self::LIST_CONTINENTS:
                return 'query listContinents {
                    localeListContinents{
                        total
                        continents {
                            name
                            code
                        }
                    }
                }';
            case self::LIST_CURRENCIES:
                return 'query listCurrencies {
                    localeListCurrencies{
                        total
                        currencies {
                            name
                            code
                            symbol
                        }
                    }
                }';
            case self::LIST_LANGUAGES:
                return 'query listLanguages {
                    localeListLanguages{
                        total
                        languages {
                            name
                            code
                        }
                    }
                }';
            case self::GET_CREDIT_CARD_ICON:
                return 'query getCreditCardIcon($code: String!) {
                    avatarsGetCreditCard(code: $code) {
                        status
                    }
                }';
            case self::GET_BROWSER_ICON:
                return 'query getBrowserIcon($code: String!) {
                    avatarsGetBrowser(code: $code) {
                        status
                    }
                }';
            case self::GET_COUNTRY_FLAG:
                return 'query getCountryFlag($code: String!) {
                    avatarsGetFlag(code: $code) {
                        status
                    }
                }';
            case self::GET_IMAGE_FROM_URL:
                return 'query getImageFromUrl($url: String!) {
                    avatarsGetImage(url: $url) {
                        status
                    }
                }';
            case self::GET_FAVICON:
                return 'query getFavicon($url: String!) {
                    avatarsGetFavicon(url: $url) {
                        status
                    }
                }';
            case self::GET_QRCODE:
                return 'query getQrCode($text: String!) {
                    avatarsGetQR(text: $text) {
                        status
                    }
                }';
            case self::GET_USER_INITIALS:
                return 'query getUserInitials($name: String!) {
                    avatarsGetInitials(name: $name) {
                        status
                    }
                }';
            case self::GET_SCREENSHOT:
                return 'query getScreenshot($url: String!, $width: Int, $height: Int, $viewportWidth: Int, $viewportHeight: Int, $scale: Float, $theme: String, $userAgent: String, $fullpage: Boolean, $locale: String, $timezone: String, $latitude: Float, $longitude: Float, $accuracy: Float, $touch: Boolean, $permissions: [String!]) {
                    avatarsGetScreenshot(url: $url, width: $width, height: $height, viewportWidth: $viewportWidth, viewportHeight: $viewportHeight, scale: $scale, theme: $theme, userAgent: $userAgent, fullpage: $fullpage, locale: $locale, timezone: $timezone, latitude: $latitude, longitude: $longitude, accuracy: $accuracy, touch: $touch, permissions: $permissions) {
                        status
                    }
                }';
            case self::GET_ACCOUNT:
                return 'query getAccount {
                    accountGet {
                        _id
                        name
                        email
                        status
                        registration
                        emailVerification
                    }
                }';
            case self::CREATE_ACCOUNT:
                return 'mutation createAccount($userId: String!, $email: String!, $password: String!, $name: String){
                    accountCreate(userId: $userId, email: $email, password: $password, name: $name) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                    }
                }';
            case self::UPDATE_ACCOUNT_NAME:
                return 'mutation updateAccountName($name: String!){
                    accountUpdateName(name: $name) {
                        _id
                        name
                        status
                        email
                        phone
                    }
                }';
            case self::UPDATE_ACCOUNT_EMAIL:
                return 'mutation updateAccountEmail($email: String!, $password: String!){
                    accountUpdateEmail(email: $email, password: $password) {
                        _id
                        name
                        status
                        email
                    }
                }';
            case self::UPDATE_ACCOUNT_PASSWORD:
                return 'mutation updateAccountPassword($password: String!, $oldPassword: String!){
                    accountUpdatePassword(password: $password, oldPassword: $oldPassword) {
                        _id
                        name
                        status
                        email
                    }
                }';
            case self::UPDATE_ACCOUNT_PHONE:
                return 'mutation updateAccountPhone($phone: String!, $password: String!){
                    accountUpdatePhone(phone: $phone, password: $password) {
                        _id
                        name
                        status
                        email
                        phone
                    }
                }';
            case self::UPDATE_ACCOUNT_PREFS:
                return 'mutation updateAccountPrefs($prefs: Assoc!){
                    accountUpdatePrefs(prefs: $prefs) {
                        _id
                        name
                        registration
                        status
                        email
                        emailVerification
                        prefs {
                          data
                        }
                    }
                }';
            case self::UPDATE_ACCOUNT_STATUS:
                return 'mutation updateAccountStatus{
                    accountUpdateStatus {
                        status
                        email
                    }
                }';
            case self::GET_ACCOUNT_SESSION:
                return 'query getAccountSession($sessionId: String!) {
                    accountGetSession(sessionId: $sessionId) {
                        _id
                        userId
                    }
                }';
            case self::CREATE_ACCOUNT_SESSION:
                return 'mutation createAccountEmailSession($email: String!, $password: String!){
                    accountCreateEmailPasswordSession(email: $email, password: $password) {
                        _id
                        userId
                        expire
                        ip
                        current
                    }
                }';
            case self::DELETE_ACCOUNT_SESSION:
                return 'mutation deleteAccountSession($sessionId: String!){
                    accountDeleteSession(sessionId: $sessionId) {
                        status
                    }
                }';
            case self::DELETE_ACCOUNT_SESSIONS:
                return 'mutation deleteAccountSessions {
                    accountDeleteSessions {
                        status
                    }
                }';
            case self::CREATE_MAGIC_URL:
                return 'mutation createMagicURL($userId: String!, $email: String!){
                    accountCreateMagicURLToken(userId: $userId, email: $email) {
                        userId
                        expire
                    }
                }';
            case self::UPDATE_MAGIC_URL:
                return 'mutation confirmMagicURL($userId: String!, $secret: String!){
                    accountUpdateMagicURLSession(userId: $userId, secret: $secret) {
                        userId
                        expire
                        provider
                        ip
                    }
                }';
            case self::CREATE_ANONYMOUS_SESSION:
                return 'mutation createAnonymousSession {
                    accountCreateAnonymousSession {
                        _id
                        userId
                    }
                }';
            case self::CREATE_ACCOUNT_JWT:
                return 'mutation createJWT{
                    accountCreateJWT {
                        jwt
                    }
                }';
            case self::GET_ACCOUNT_PREFS:
                return 'query getAccountPreferences {
                    accountGetPrefs { 
                        data 
                    }
                }';
            case self::GET_ACCOUNT_SESSIONS:
                return 'query listAccountSessions {
                    accountListSessions {
                        total
                        sessions {
                            _id
                            userId
                            expire
                        }
                    }
                }';
            case self::CREATE_PASSWORD_RECOVERY:
                return 'mutation createPasswordRecovery($email: String!, $url: String!){
                    accountCreateRecovery(email: $email, url: $url) {
                        userId
                        secret
                        expire
                    }
                }';
            case self::UPDATE_PASSWORD_RECOVERY:
                return 'mutation confirmPasswordRecovery($userId: String!, $secret: String!, $password: String!) {
                    accountUpdateRecovery(userId: $userId, secret: $secret, password: $password) {
                        userId
                        secret
                        expire
                    }
                }';
            case self::CREATE_EMAIL_VERIFICATION:
                return 'mutation createVerification($url: String!){
                    accountCreateVerification(url: $url) {
                        userId
                        secret
                        expire
                    }
                }';
            case self::UPDATE_EMAIL_VERIFICATION:
                return 'mutation confirmVerification($userId: String!, $secret: String!) {
                    accountUpdateVerification(userId: $userId, secret: $secret) {
                        userId
                        secret
                        expire
                    }
                }';
            case self::CREATE_PHONE_VERIFICATION:
                return 'mutation createPhoneVerification {
                    accountCreatePhoneVerification {
                        userId
                        secret
                        expire
                    }
                }';
            case self::UPDATE_PHONE_VERIFICATION:
                return 'mutation confirmPhoneVerification($userId: String!, $phoneVerification: Boolean!) {
                    accountUpdatePhoneVerification(userId: $userId, phoneVerification: $phoneVerification) {
                        userId
                        secret
                        expire
                    }
                }';
            case self::GET_TEAM:
                return 'query getTeam($teamId: String!){
                        teamsGet(teamId: $teamId) {
                            _id
                            name
                            total
                        }
                    }';
            case self::GET_TEAM_PREFERENCES:
                return 'query getTeamPreferences($teamId: String!) {
                    teamsGetPrefs(teamId: $teamId) {
                        data
                    }
                }';
            case self::GET_TEAMS:
                return 'query listTeams {
                    teamsList {
                        total
                        teams {
                            name
                            total
                        }
                    }
                }';
            case self::CREATE_TEAM:
                return 'mutation createTeam($teamId: String!, $name: String!, $roles: [String]){
                    teamsCreate(teamId: $teamId, name : $name, roles: $roles) {
                        _id
                        name
                        total
                    }
                }';
            case self::UPDATE_TEAM_NAME:
                return 'mutation updateTeamName($teamId: String!, $name: String!){
                        teamsUpdateName(teamId: $teamId, name : $name) {
                            _id
                            name
                            total
                        }
                    }';
            case self::UPDATE_TEAM_PREFERENCES:
                return 'mutation updateTeamPrefs($teamId: String!, $prefs: Assoc!){
                    teamsUpdatePrefs(teamId: $teamId, prefs: $prefs) {
                        data
                    }
                }';
            case self::DELETE_TEAM:
                return 'mutation deleteTeam($teamId: String!){
                    teamsDelete(teamId: $teamId) {
                        status
                    }
                }';
            case self::GET_TEAM_MEMBERSHIP:
                return 'query getTeamMembership($teamId: String!, $membershipId: String!){
                    teamsGetMembership(teamId: $teamId, membershipId: $membershipId) {
                        _id
                        teamId
                        userId
                        userName
                        userEmail
                    }
                }';
            case self::GET_TEAM_MEMBERSHIPS:
                return 'query listTeamMemberships($teamId: String!){
                    teamsListMemberships(teamId: $teamId) {
                        total
                        memberships {
                            _id
                            teamId
                            userId
                            userName
                            userEmail
                        }
                    }
                }';
            case self::CREATE_TEAM_MEMBERSHIP:
                return 'mutation createTeamMembership($teamId: String!, $email: String!, $name: String, $roles: [String!]!, $url: String!){
                    teamsCreateMembership(teamId: $teamId, email: $email, name : $name, roles: $roles, url: $url) {
                        _id
                        userId
                        teamId
                        userName 
                        userEmail
                        invited 
                        joined 
                        confirm
                        roles
                    }
                }';
            case self::UPDATE_TEAM_MEMBERSHIP:
                return 'mutation updateTeamMembership($teamId: String!, $membershipId: String!, $roles: [String!]!){
                    teamsUpdateMembership(teamId: $teamId, membershipId: $membershipId, roles: $roles) {
                        _id
                        userId
                        teamId
                        userName 
                        userEmail
                        invited 
                        joined 
                        confirm
                        roles
                    }
                }';
            case self::UPDATE_TEAM_MEMBERSHIP_STATUS:
                return 'mutation updateTeamMembership($teamId: String!, $membershipId: String!, $userId: String!, $secret: String!){
                    teamsUpdateMembershipStatus(teamId: $teamId, membershipId: $membershipId, userId: $userId, secret: $secret ) {
                        _id
                        userId
                        teamId
                        userName 
                        userEmail
                        invited 
                        joined 
                        confirm
                        roles
                    }
                }';
            case self::DELETE_TEAM_MEMBERSHIP:
                return 'mutation deleteTeamMembership($teamId: String!, $membershipId: String!){
                    teamsDeleteMembership(teamId: $teamId, membershipId: $membershipId) {
                        status
                    }
                }';
            case self::GET_FUNCTION:
                return 'query getFunction($functionId: String!) { 
                    functionsGet(functionId: $functionId) {
                        _id
                        name
                        runtime
                        execute
                    }
                }';
            case self::GET_FUNCTIONS:
                return 'query listFunctions {
                    functionsList {
                        total
                        functions {
                            _id
                            name
                            runtime
                            execute
                        }
                    }
                }';
            case self::GET_RUNTIMES:
                return 'query listRuntimes {
                    functionsListRuntimes {
                        total
                        runtimes {
                            name
                            version
                            supports
                        }
                    }
                }';
            case self::GET_DEPLOYMENTS:
                return 'query listDeployments($functionId: String!) {
                    functionsListDeployments(functionId: $functionId) {
                        total
                        deployments {
                            _id
                            buildLogs
                        }
                    }
                }';
            case self::GET_DEPLOYMENT:
                return 'query getDeployment($functionId: String!, $deploymentId: String!) {
                    functionsGetDeployment(functionId: $functionId, deploymentId: $deploymentId) {
                        _id
                        resourceId
                        buildId
                        buildLogs
                        status
                    }
                }';
            case self::CREATE_FUNCTION:
                return 'mutation createFunction($functionId: String!, $name: String!, $runtime: String!, $execute: [String!]!, $events: [String], $schedule: String, $timeout: Int, $entrypoint: String!) {
                    functionsCreate(functionId: $functionId, name: $name, execute: $execute, runtime: $runtime, events: $events, schedule: $schedule, timeout: $timeout, entrypoint: $entrypoint) {
                        _id
                        name
                        runtime
                        execute
                    }
                }';
            case self::UPDATE_FUNCTION:
                return 'mutation updateFunction($functionId: String!, $name: String!, $execute: [String!]!, $runtime: String!, $entrypoint: String!, $events: [String], $schedule: String, $timeout: Int) {
                    functionsUpdate(functionId: $functionId, name: $name, execute: $execute, runtime: $runtime, entrypoint: $entrypoint, events: $events, schedule: $schedule, timeout: $timeout) {
                        _id
                        name
                        runtime
                        execute
                    }
                }';
            case self::UPDATE_DEPLOYMENT:
                return 'mutation updateFunctionDeployment($functionId: String!, $deploymentId: String!) {
                    functionsUpdateDeployment(functionId: $functionId, deploymentId: $deploymentId) {
                        _id
                        name
                        runtime
                        execute
                    }
                }';
            case self::DELETE_FUNCTION:
                return 'mutation deleteFunction($functionId: String!) {
                    functionsDelete(functionId: $functionId) {
                        status
                    }
                }';
            case self::CREATE_VARIABLE:
                return 'mutation createVariable($functionId: String!, $key: String!, $value: String!) {
                    functionsCreateVariable(functionId: $functionId, key: $key, value: $value) {
                        _id
                        key
                        value
                    }
                }';
            case self::GET_VARIABLES:
                return 'query listVariables($functionId: String!) {
                    functionsListVariables(functionId: $functionId) {
                        total
                        variables {
                            _id
                            key
                            value
                        }
                    }
                }';
            case self::GET_VARIABLE:
                return 'query getVariable($functionId: String!, $variableId: String!) {
                    functionsGetVariable(functionId: $functionId, variableId: $variableId) {
                        _id
                        key
                        value
                    }
                }';
            case self::UPDATE_VARIABLE:
                return 'mutation updateVariable($functionId: String!, $variableId: String!, $key: String!, $value: String) {
                    functionsUpdateVariable(functionId: $functionId, variableId: $variableId, key: $key, value: $value) {
                        _id
                        key
                        value
                    }
                }';
            case self::DELETE_VARIABLE:
                return 'mutation deleteVariable($functionId: String!, $variableId: String!) {
                    functionsDeleteVariable(functionId: $functionId, variableId: $variableId) {
                        status
                    }
                }';
            case self::CREATE_DEPLOYMENT:
                return 'mutation createDeployment($functionId: String!, $code: InputFile!, $activate: Boolean!) {
                    functionsCreateDeployment(functionId: $functionId, code: $code, activate: $activate) {
                        _id
                        buildId
                        entrypoint
                        buildSize
                        status
                        buildLogs
                    }
                }';
            case self::DELETE_DEPLOYMENT:
                return 'mutation deleteDeployment($functionId: String!, $deploymentId: String!) {
                    functionsDeleteDeployment(functionId: $functionId, deploymentId: $deploymentId) {
                        status
                    }
                }';
            case self::GET_EXECUTION:
                return 'query getExecution($functionId: String!$executionId: String!) {
                    functionsGetExecution(functionId: $functionId, executionId: $executionId) {
                        _id
                        resourceId
                        resourceType
                        status
                        logs
                        errors
                    }
                }';
            case self::GET_EXECUTIONS:
                return 'query listExecutions($functionId: String!) {
                    functionsListExecutions(functionId: $functionId) {
                        total
                        executions {
                            _id
                            resourceId
                            resourceType
                            status
                            logs
                            errors
                        }
                    }
                }';
            case self::CREATE_EXECUTION:
                return 'mutation createExecution($functionId: String!, $body: String, $async: Boolean) {
                    functionsCreateExecution(functionId: $functionId, body: $body, async: $async) {
                        _id
                        resourceId
                        resourceType
                        status
                        logs
                        errors
                    }
                }';
            case self::DELETE_EXECUTION:
                return 'mutation deleteExecution($functionId: String!, $executionId: String!) {
                    functionsDeleteExecution(functionId: $functionId, executionId: $executionId) {
                        status
                    }
                }';
            case self::RETRY_BUILD:
                return 'mutation retryBuild($functionId: String!, $deploymentId: String!, $buildId: String!) {
                    functionsCreateDuplicateDeployment(functionId: $functionId, deploymentId: $deploymentId, buildId: $buildId) {
                        status
                    }
                }';
            case self::CREATE_BUCKET:
                return 'mutation createBucket($bucketId: String!, $name: String!, $fileSecurity: Boolean, $permissions: [String!]) {
                    storageCreateBucket(bucketId: $bucketId, name: $name, fileSecurity: $fileSecurity, permissions: $permissions) {
                        _id
                        _createdAt
                        _updatedAt
                        _permissions
                        name
                        enabled
                        fileSecurity
                    }
                }';
            case self::GET_BUCKETS:
                return 'query getBuckets {
                    storageListBuckets {
                        total
                        buckets {
                            _id
                            name
                            enabled,
                            totalSize
                        }
                    }
                }';
            case self::GET_BUCKET:
                return 'query getBucket($bucketId: String!) {
                    storageGetBucket(bucketId: $bucketId) {
                        _id
                        name
                        enabled
                        totalSize
                    }
                }';
            case self::UPDATE_BUCKET:
                return 'mutation updateBucket($bucketId: String!, $name: String!, $fileSecurity: Boolean, $permissions: [String!]) {
                    storageUpdateBucket(bucketId: $bucketId, name: $name, fileSecurity: $fileSecurity, permissions: $permissions) {
                        _id
                        name
                        enabled
                    }
                }';
            case self::DELETE_BUCKET:
                return 'mutation deleteBucket($bucketId: String!) {
                    storageDeleteBucket(bucketId: $bucketId) {
                        status
                    }
                }';
            case self::CREATE_FILE:
                return 'mutation createFile($bucketId: String!, $fileId: String!, $file: InputFile!, $permissions: [String!]) {
                    storageCreateFile(bucketId: $bucketId, fileId: $fileId, file: $file, permissions: $permissions) {
                        _id
                        bucketId
                        name
                    }
                }';
            case self::GET_FILES:
                return 'query getFiles($bucketId: String!) {
                    storageListFiles(bucketId: $bucketId) {
                        total
                        files {
                            _id
                            name
                        }
                    }
                }';
            case self::GET_FILE:
                return 'query getFile($bucketId: String!, $fileId: String!) {
                    storageGetFile(bucketId: $bucketId, fileId: $fileId) {
                        _id
                        name
                    }
                }';
            case self::GET_FILE_PREVIEW:
                return 'query getFilePreview($bucketId: String!, $fileId: String!, $width: Int, $height: Int) {
                    storageGetFilePreview(bucketId: $bucketId, fileId: $fileId, width: $width, height: $height) {
                        status
                    }
                }';
            case self::GET_FILE_DOWNLOAD:
                return 'query getFileDownload($bucketId: String!, $fileId: String!) {
                    storageGetFileDownload(bucketId: $bucketId, fileId: $fileId) {
                        status
                    }
                }';
            case self::GET_FILE_VIEW:
                return 'query getFileView($bucketId: String!, $fileId: String!) {
                    storageGetFileView(bucketId: $bucketId, fileId: $fileId) {
                        status
                    }
                }';
            case self::UPDATE_FILE:
                return 'mutation updateFile($bucketId: String!, $fileId: String!, $permissions: [String!]) {
                    storageUpdateFile(bucketId: $bucketId, fileId: $fileId, permissions: $permissions) {
                        _id
                        name
                    }
                }';
            case self::DELETE_FILE:
                return 'mutation deleteFile($bucketId: String!, $fileId: String!) {
                    storageDeleteFile(bucketId: $bucketId, fileId: $fileId) {
                        status
                    }
                }';
            case self::CREATE_MAILGUN_PROVIDER:
                return 'mutation createMailgunProvider($providerId: String!, $name: String!, $domain: String!, $apiKey: String!, $fromName: String!, $fromEmail: String!, $isEuRegion: Boolean!, $replyToName: String, $replyToEmail: String) {
                    messagingCreateMailgunProvider(providerId: $providerId, name: $name, domain: $domain, apiKey: $apiKey, fromName: $fromName, fromEmail: $fromEmail, isEuRegion: $isEuRegion, replyToName: $replyToName, replyToEmail: $replyToEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_SENDGRID_PROVIDER:
                return 'mutation createSendgridProvider($providerId: String!, $name: String!, $fromName: String!, $fromEmail: String!, $apiKey: String!, $replyToName: String, $replyToEmail: String) {
                    messagingCreateSendgridProvider(providerId: $providerId, name: $name, fromName: $fromName, fromEmail: $fromEmail, apiKey: $apiKey, replyToName: $replyToName, replyToEmail: $replyToEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_RESEND_PROVIDER:
                return 'mutation createResendProvider($providerId: String!, $name: String!, $apiKey: String!, $fromName: String!, $fromEmail: String!, $replyToName: String, $replyToEmail: String) {
                    messagingCreateResendProvider(providerId: $providerId, name: $name, apiKey: $apiKey, fromName: $fromName, fromEmail: $fromEmail, replyToName: $replyToName, replyToEmail: $replyToEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_SMTP_PROVIDER:
                return 'mutation createSmtpProvider($providerId: String!, $name: String!, $host: String!, $port: Int!, $username: String!, $password: String!, $encryption: String!, $autoTLS: Boolean! $fromName: String!, $fromEmail: String!, $replyToName: String, $replyToEmail: String) {
                    messagingCreateSmtpProvider(providerId: $providerId, name: $name, host: $host, port: $port, username: $username, password: $password, encryption: $encryption, autoTLS: $autoTLS, fromName: $fromName, fromEmail: $fromEmail, replyToName: $replyToName, replyToEmail: $replyToEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_TWILIO_PROVIDER:
                return 'mutation createTwilioProvider($providerId: String!, $name: String!, $from: String!, $accountSid: String!, $authToken: String!) {
                    messagingCreateTwilioProvider(providerId: $providerId, name: $name, from: $from, accountSid: $accountSid, authToken: $authToken) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_TELESIGN_PROVIDER:
                return 'mutation createTelesignProvider($providerId: String!, $name: String!, $from: String!, $customerId: String!, $apiKey: String!) {
                    messagingCreateTelesignProvider(providerId: $providerId, name: $name, from: $from, customerId: $customerId, apiKey: $apiKey) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_TEXTMAGIC_PROVIDER:
                return 'mutation createTextmagicProvider($providerId: String!, $name: String!, $from: String!, $username: String!, $apiKey: String!) {
                    messagingCreateTextmagicProvider(providerId: $providerId, name: $name, from: $from, username: $username, apiKey: $apiKey) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_MSG91_PROVIDER:
                return 'mutation createMsg91Provider($providerId: String!, $name: String!, $templateId: String!, $senderId: String!, $authKey: String!, $enabled: Boolean) {
                    messagingCreateMsg91Provider(providerId: $providerId, name: $name, templateId: $templateId, senderId: $senderId, authKey: $authKey, enabled: $enabled) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_VONAGE_PROVIDER:
                return 'mutation createVonageProvider($providerId: String!, $name: String!, $from: String!, $apiKey: String!, $apiSecret: String!) {
                    messagingCreateVonageProvider(providerId: $providerId, name: $name, from: $from, apiKey: $apiKey, apiSecret: $apiSecret) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_FCM_PROVIDER:
                return 'mutation createFcmProvider($providerId: String!, $name: String!, $serviceAccountJSON: Json) {
                    messagingCreateFcmProvider(providerId: $providerId, name: $name, serviceAccountJSON: $serviceAccountJSON) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::CREATE_APNS_PROVIDER:
                return 'mutation createApnsProvider($providerId: String!, $name: String!, $authKey: String!, $authKeyId: String!, $teamId: String!, $bundleId: String!) {
                    messagingCreateApnsProvider(providerId: $providerId, name: $name, authKey: $authKey, authKeyId: $authKeyId, teamId: $teamId, bundleId: $bundleId) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::LIST_PROVIDERS:
                return 'query listProviders {
                    messagingListProviders {
                        total
                        providers {
                            _id
                            name
                            provider
                            type

                            enabled
                        }
                    }
                }';
            case self::GET_PROVIDER:
                return 'query getProvider($providerId: String!) {
                    messagingGetProvider(providerId: $providerId) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_MAILGUN_PROVIDER:
                return 'mutation updateMailgunProvider($providerId: String!, $name: String!, $domain: String!, $apiKey: String!, $isEuRegion: Boolean, $enabled: Boolean, $fromName: String, $fromEmail: String) {
                    messagingUpdateMailgunProvider(providerId: $providerId, name: $name, domain: $domain, apiKey: $apiKey, isEuRegion: $isEuRegion, enabled: $enabled, fromName: $fromName, fromEmail: $fromEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_SENDGRID_PROVIDER:
                return 'mutation messagingUpdateSendgridProvider($providerId: String!, $name: String!, $apiKey: String!, $enabled: Boolean, $fromName: String, $fromEmail: String) {
                    messagingUpdateSendgridProvider(providerId: $providerId, name: $name, apiKey: $apiKey, enabled: $enabled, fromName: $fromName, fromEmail: $fromEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_RESEND_PROVIDER:
                return 'mutation messagingUpdateResendProvider($providerId: String!, $name: String!, $apiKey: String!, $enabled: Boolean, $fromName: String, $fromEmail: String, $replyToName: String, $replyToEmail: String) {
                    messagingUpdateResendProvider(providerId: $providerId, name: $name, apiKey: $apiKey, enabled: $enabled, fromName: $fromName, fromEmail: $fromEmail, replyToName: $replyToName, replyToEmail: $replyToEmail) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_SMTP_PROVIDER:
                return 'mutation updateSmtpProvider($providerId: String!, $name: String!, $host: String!, $port: Int!, $username: String!, $password: String!, $encryption: String!, $autoTLS: Boolean!, $fromName: String, $fromEmail: String, $enabled: Boolean) {
                    messagingUpdateSmtpProvider(providerId: $providerId, name: $name, host: $host, port: $port, username: $username, password: $password, encryption: $encryption, autoTLS: $autoTLS, fromName: $fromName, fromEmail: $fromEmail, enabled: $enabled) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_TWILIO_PROVIDER:
                return 'mutation updateTwilioProvider($providerId: String!, $name: String!, $accountSid: String!, $authToken: String!) {
                    messagingUpdateTwilioProvider(providerId: $providerId, name: $name, accountSid: $accountSid, authToken: $authToken) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_TELESIGN_PROVIDER:
                return 'mutation updateTelesignProvider($providerId: String!, $name: String!, $customerId: String!, $apiKey: String!) {
                    messagingUpdateTelesignProvider(providerId: $providerId, name: $name, customerId: $customerId, apiKey: $apiKey) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_TEXTMAGIC_PROVIDER:
                return 'mutation updateTextmagicProvider($providerId: String!, $name: String!, $username: String!, $apiKey: String!) {
                    messagingUpdateTextmagicProvider(providerId: $providerId, name: $name, username: $username, apiKey: $apiKey) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_MSG91_PROVIDER:
                return 'mutation updateMsg91Provider($providerId: String!, $name: String!, $templateId: String!, $senderId: String!, $authKey: String!) {
                    messagingUpdateMsg91Provider(providerId: $providerId, name: $name, templateId: $templateId, senderId: $senderId, authKey: $authKey) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_VONAGE_PROVIDER:
                return 'mutation updateVonageProvider($providerId: String!, $name: String!, $apiKey: String!, $apiSecret: String!) {
                    messagingUpdateVonageProvider(providerId: $providerId, name: $name, apiKey: $apiKey, apiSecret: $apiSecret) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_FCM_PROVIDER:
                return 'mutation updateFcmProvider($providerId: String!, $name: String!, $serviceAccountJSON: Json) {
                    messagingUpdateFcmProvider(providerId: $providerId, name: $name, serviceAccountJSON: $serviceAccountJSON) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::UPDATE_APNS_PROVIDER:
                return 'mutation updateApnsProvider($providerId: String!, $name: String!, $authKey: String!, $authKeyId: String!, $teamId: String!, $bundleId: String!) {
                    messagingUpdateApnsProvider(providerId: $providerId, name: $name, authKey: $authKey, authKeyId: $authKeyId, teamId: $teamId, bundleId: $bundleId) {
                        _id
                        name
                        provider
                        type
                        enabled
                    }
                }';
            case self::DELETE_PROVIDER:
                return 'mutation deleteProvider($providerId: String!) {
                    messagingDeleteProvider(providerId: $providerId) {
                        status
                    }
                }';
            case self::CREATE_TOPIC:
                return 'mutation createTopic($topicId: String!, $name: String!) {
                    messagingCreateTopic(topicId: $topicId, name: $name) {
                        _id
                        name
                        emailTotal
                        smsTotal
                        pushTotal
                    }
                }';
            case self::LIST_TOPICS:
                return 'query listTopics {
                    messagingListTopics {
                        total
                        topics {
                            _id
                            name
                            emailTotal
                            smsTotal
                            pushTotal
                        }
                    }
                }';
            case self::GET_TOPIC:
                return 'query getTopic($topicId: String!) {
                    messagingGetTopic(topicId: $topicId) {
                        _id
                        name
                        emailTotal
                        smsTotal
                        pushTotal
                    }
                }';
            case self::UPDATE_TOPIC:
                return 'mutation updateTopic($topicId: String!, $name: String!) {
                    messagingUpdateTopic(topicId: $topicId, name: $name) {
                        _id
                        name
                        emailTotal
                        smsTotal
                        pushTotal
                    }
                }';
            case self::DELETE_TOPIC:
                return 'mutation deleteTopic($topicId: String!) {
                    messagingDeleteTopic(topicId: $topicId) {
                        status
                    }
                }';
            case self::CREATE_SUBSCRIBER:
                return 'mutation createSubscriber($subscriberId: String!, $targetId: String!, $topicId: String!) {
                    messagingCreateSubscriber(subscriberId: $subscriberId, targetId: $targetId, topicId: $topicId) {
                        _id
                        targetId
                        topicId
                        userName
                        target {
                            _id
                            userId
                            name
                            providerType
                            identifier
                        }
                    }
                }';
            case self::LIST_SUBSCRIBERS:
                return 'query listSubscribers($topicId: String!) {
                    messagingListSubscribers(topicId: $topicId) {
                        total
                        subscribers {
                            _id
                            targetId
                            topicId
                            userName
                            target {
                                _id
                                userId
                                name
                                providerType
                                identifier
                            }
                        }
                    }
                }';
            case self::GET_SUBSCRIBER:
                return 'query getSubscriber($topicId: String!, $subscriberId: String!) {
                    messagingGetSubscriber(topicId: $topicId, subscriberId: $subscriberId) {
                        _id
                        targetId
                        topicId
                        userName
                        target {
                            _id
                            userId
                            name
                            providerType
                            identifier
                        }
                    }
                }';
            case self::DELETE_SUBSCRIBER:
                return 'mutation deleteSubscriber($topicId: String!, $subscriberId: String!) {
                    messagingDeleteSubscriber(topicId: $topicId, subscriberId: $subscriberId) {
                        status
                    }
            }';
            case self::CREATE_EMAIL:
                return 'mutation createEmail($messageId: String!, $topics: [String!], $users: [String!], $targets: [String!], $subject: String!, $content: String!, $status: String, $html: Boolean, $cc: [String], $bcc: [String], $scheduledAt: String) {
                    messagingCreateEmail(messageId: $messageId, topics: $topics, users: $users, targets: $targets, subject: $subject, content: $content, status: $status, html: $html, cc: $cc, bcc: $bcc, scheduledAt: $scheduledAt) {
                        _id
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::CREATE_SMS:
                return 'mutation createSMS($messageId: String!, $topics: [String!], $users: [String!], $targets: [String!], $content: String!, $status: String, $scheduledAt: String) {
                    messagingCreateSMS(messageId: $messageId, topics: $topics, users: $users, targets: $targets, content: $content, status: $status, scheduledAt: $scheduledAt) {
                        _id
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::CREATE_PUSH_NOTIFICATION:
                return 'mutation createPushNotification($messageId: String!, $topics: [String!], $users: [String!], $targets: [String!], $title: String!, $body: String!, $data: Json, $action: String, $icon: String, $sound: String, $color: String, $tag: String, $badge: String, $status: String, $scheduledAt: String) {
                    messagingCreatePushNotification(messageId: $messageId, topics: $topics, users: $users, targets: $targets, title: $title, body: $body, data: $data, action: $action, icon: $icon, sound: $sound, color: $color, tag: $tag, badge: $badge, status: $status, scheduledAt: $scheduledAt) {
                        _id
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::LIST_MESSAGES:
                return 'query listMessages {
                    messagingListMessages {
                        total
                        messages {
                            _id
                            providerType
                            topics
                            users
                            targets
                            scheduledAt
                            deliveredAt
                            deliveryErrors
                            deliveredTotal
                            status
                        }
                    }
                }';
            case self::GET_MESSAGE:
                return 'query getMessage($messageId: String!) {
                    messagingGetMessage(messageId: $messageId) {
                        _id
                        providerType
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::UPDATE_EMAIL:
                return 'mutation updateEmail($messageId: String!, $topics: [String!], $users: [String!], $targets: [String!], $subject: String, $content: String, $status: String, $html: Boolean, $cc: [String], $bcc: [String], $scheduledAt: String) {
                    messagingUpdateEmail(messageId: $messageId, topics: $topics, users: $users, targets: $targets, subject: $subject, content: $content, status: $status, html: $html, cc: $cc, bcc: $bcc, scheduledAt: $scheduledAt) {
                        _id
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::UPDATE_SMS:
                return 'mutation updateSMS($messageId: String!, $topics: [String!], $users: [String!], $targets: [String!], $content: String, $status: String, $scheduledAt: String) {
                    messagingUpdateSMS(messageId: $messageId, topics: $topics, users: $users, targets: $targets, content: $content, status: $status, scheduledAt: $scheduledAt) {
                        _id
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::UPDATE_PUSH_NOTIFICATION:
                return 'mutation updatePushNotification($messageId: String!, $topics: [String!], $users: [String!], $targets: [String!], $title: String, $body: String, $data: Json, $action: String, $icon: String, $sound: String, $color: String, $tag: String, $badge: String, $status: String, $scheduledAt: String) {
                    messagingUpdatePushNotification(messageId: $messageId, topics: $topics, users: $users, targets: $targets, title: $title, body: $body, data: $data, action: $action, icon: $icon, sound: $sound, color: $color, tag: $tag, badge: $badge, status: $status, scheduledAt: $scheduledAt) {
                        _id
                        topics
                        users
                        targets
                        scheduledAt
                        deliveredAt
                        deliveryErrors
                        deliveredTotal
                        status
                    }
                }';
            case self::COMPLEX_QUERY_COLLECTION:
                return 'mutation complex($databaseId: String!, $databaseName: String!, $collectionId: String!, $collectionName: String!, $documentSecurity: Boolean!, $collectionPermissions: [String!]!) {
                    databasesCreate(databaseId: $databaseId, name: $databaseName) {
                        _id
                        name
                    }
                    databasesCreateCollection(databaseId: $databaseId, collectionId: $collectionId, name: $collectionName, documentSecurity: $documentSecurity, permissions: $collectionPermissions) {
                        _id
                        _createdAt
                        _updatedAt
                        _permissions
                        databaseId
                        name
                        documentSecurity
                        attributes {
                            ...attributeProperties
                        }
                        indexes {
                            key
                            type
                            status
                        }
                    }
                    databasesCreateStringAttribute(databaseId: $databaseId, collectionId: $collectionId, key: "name", size: 255, required: true) {
                        key
                        type
                        status
                        size
                        required
                        default
                        array
                    }
                    databasesCreateIntegerAttribute(databaseId: $databaseId, collectionId: $collectionId, key: "age", min: 0, max: 150, required: true) {
                        key
                        type
                        status
                        required
                        min
                        max
                        default
                        array
                    }
                    databasesCreateBooleanAttribute(databaseId: $databaseId, collectionId: $collectionId, key: "alive", required: false, default: true) {
                        key
                        type
                        status
                        required
                        default
                        array
                    }
                    user1: usersCreate(userId: "unique()", email: "test1@appwrite.io", password: "password", name: "Tester 1") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user2: usersCreate(userId: "unique()", email: "test2@appwrite.io", password: "password", name: "Tester 2") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user3: usersCreate(userId: "unique()", email: "test3@appwrite.io", password: "password", name: "Tester 3") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user4: usersCreate(userId: "unique()", email: "test4@appwrite.io", password: "password", name: "Tester 4") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user5: usersCreate(userId: "unique()", email: "test5@appwrite.io", password: "password", name: "Tester 5") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user6: usersCreate(userId: "unique()", email: "test6@appwrite.io", password: "password", name: "Tester 6") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user7: usersCreate(userId: "unique()", email: "test7@appwrite.io", password: "password", name: "Tester 7") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user8: usersCreate(userId: "unique()", email: "test8@appwrite.io", password: "password", name: "Tester 8") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user9: usersCreate(userId: "unique()", email: "test9@appwrite.io", password: "password", name: "Tester 9") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user10: usersCreate(userId: "unique()", email: "test10@appwrite.io", password: "password", name: "Tester 10") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user11: usersCreate(userId: "unique()", email: "test11@appwrite.io", password: "password", name: "Tester 11") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user12: usersCreate(userId: "unique()", email: "test12@appwrite.io", password: "password", name: "Tester 5") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                }' . PHP_EOL . self::FRAGMENT_ATTRIBUTES;
            case self::COMPLEX_QUERY_TABLE:
                return 'mutation complex($databaseId: String!, $databaseName: String!, $tableId: String!, $tableName: String!, $rowSecurity: Boolean!, $tablePermissions: [String!]!) {
                    databasesCreate(databaseId: $databaseId, name: $databaseName) {
                        _id
                        name
                    }
                    tablesDBCreate(databaseId: $databaseId, tableId: $tableId, name: $tableName, rowSecurity: $rowSecurity, permissions: $tablePermissions) {
                        _id
                        _createdAt
                        _updatedAt
                        _permissions
                        databaseId
                        name
                        rowSecurity
                        columns {
                            ...columnProperties
                        }
                        indexes {
                            key
                            type
                            status
                        }
                    }
                    tablesDBCreateStringColumn(databaseId: $databaseId, tableId: $tableId, key: "name", size: 255, required: true) {
                        key
                        type
                        status
                        size
                        required
                        default
                        array
                    }
                    tablesDBCreateIntegerColumn(databaseId: $databaseId, tableId: $tableId, key: "age", min: 0, max: 150, required: true) {
                        key
                        type
                        status
                        required
                        min
                        max
                        default
                        array
                    }
                    tablesDBCreateBooleanColumn(databaseId: $databaseId, tableId: $tableId, key: "alive", required: false, default: true) {
                        key
                        type
                        status
                        required
                        default
                        array
                    }
                    user1: usersCreate(userId: "unique()", email: "test1@appwrite.io", password: "password", name: "Tester 1") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user2: usersCreate(userId: "unique()", email: "test2@appwrite.io", password: "password", name: "Tester 2") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user3: usersCreate(userId: "unique()", email: "test3@appwrite.io", password: "password", name: "Tester 3") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user4: usersCreate(userId: "unique()", email: "test4@appwrite.io", password: "password", name: "Tester 4") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user5: usersCreate(userId: "unique()", email: "test5@appwrite.io", password: "password", name: "Tester 5") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user6: usersCreate(userId: "unique()", email: "test6@appwrite.io", password: "password", name: "Tester 6") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user7: usersCreate(userId: "unique()", email: "test7@appwrite.io", password: "password", name: "Tester 7") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user8: usersCreate(userId: "unique()", email: "test8@appwrite.io", password: "password", name: "Tester 8") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user9: usersCreate(userId: "unique()", email: "test9@appwrite.io", password: "password", name: "Tester 9") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user10: usersCreate(userId: "unique()", email: "test10@appwrite.io", password: "password", name: "Tester 10") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user11: usersCreate(userId: "unique()", email: "test11@appwrite.io", password: "password", name: "Tester 11") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                    user12: usersCreate(userId: "unique()", email: "test12@appwrite.io", password: "password", name: "Tester 5") {
                        _id
                        _createdAt
                        _updatedAt
                        name
                        phone
                        email
                        status
                        registration
                        passwordUpdate
                        emailVerification
                        phoneVerification
                        prefs {
                            data
                        }
                    }
                }' . PHP_EOL . self::FRAGMENT_COLUMNS;
        }

        throw new \InvalidArgumentException('Invalid query type');
    }

    // Function-related methods
    protected string $stdout = '';
    protected string $stderr = '';

    protected function packageFunction(string $function): CURLFile
    {
        $folderPath = realpath(__DIR__ . '/../../../resources/functions') . "/$function";
        $tarPath = \sys_get_temp_dir() . '/appwrite-function-' . $function . '-' . \getmypid() . '-' . \uniqid('', true) . '.tar.gz';

        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->option('--exclude', 'node_modules')
            ->flag('-czf')
            ->argument($tarPath)
            ->option('-C', $folderPath)
            ->argument('.');
        Console::execute($tar, '', $this->stdout, $this->stderr);

        if (filesize($tarPath) > 1024 * 1024 * 5) {
            throw new \Exception('Code package is too large. Use the chunked upload method instead.');
        }

        register_shutdown_function(static function () use ($tarPath) {
            if (\is_file($tarPath)) {
                @\unlink($tarPath);
            }
        });

        return new CURLFile($tarPath, 'application/x-gzip', \basename($tarPath));
    }

    private static array $joinPermissionsCache = [];

    private string $graphqlApi = 'legacy';

    /**
     * @return array<string, array{string}>
     */
    public static function graphqlDatabaseApis(): array
    {
        return [
            'legacy' => ['legacy'],
            'tablesdb' => ['tablesdb'],
        ];
    }

    protected function isTablesDB(): bool
    {
        return $this->graphqlApi === 'tablesdb';
    }

    protected function joinApiBase(): string
    {
        return $this->isTablesDB() ? '/tablesdb' : '/databases';
    }

    protected function joinContainerUrl(string $databaseId, string $containerId = ''): string
    {
        $resource = $this->isTablesDB() ? 'tables' : 'collections';
        $base = $this->joinApiBase() . '/' . $databaseId . '/' . $resource;

        return $containerId !== '' ? $base . '/' . $containerId : $base;
    }

    protected function joinSchemaUrl(string $databaseId, string $containerId, string $type = ''): string
    {
        $resource = $this->isTablesDB() ? 'columns' : 'attributes';
        $base = $this->joinContainerUrl($databaseId, $containerId) . '/' . $resource;

        return $type !== '' ? $base . '/' . $type : $base;
    }

    protected function joinRecordUrl(string $databaseId, string $containerId, string $recordId = ''): string
    {
        $resource = $this->isTablesDB() ? 'rows' : 'documents';
        $base = $this->joinContainerUrl($databaseId, $containerId) . '/' . $resource;

        return $recordId !== '' ? $base . '/' . $recordId : $base;
    }

    protected function joinSecurityParam(): string
    {
        return $this->isTablesDB() ? 'rowSecurity' : 'documentSecurity';
    }

    protected function joinContainerIdParam(): string
    {
        return $this->isTablesDB() ? 'tableId' : 'collectionId';
    }

    protected function joinRecordIdParam(): string
    {
        return $this->isTablesDB() ? 'rowId' : 'documentId';
    }

    protected function joinServerHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
    }

    protected function createJoinAttribute(string $databaseId, string $containerId, string $type, array $payload): array
    {
        return $this->client->call(
            Client::METHOD_POST,
            $this->joinSchemaUrl($databaseId, $containerId, $type),
            $this->joinServerHeaders(),
            $payload
        );
    }

    protected function waitForJoinAttribute(string $databaseId, string $containerId, string $key): void
    {
        $this->assertEventually(function () use ($databaseId, $containerId, $key) {
            $attribute = $this->client->call(
                Client::METHOD_GET,
                $this->joinSchemaUrl($databaseId, $containerId) . '/' . $key,
                $this->joinServerHeaders()
            );

            $this->assertSame(200, $attribute['headers']['status-code']);
            $this->assertSame('available', $attribute['body']['status'] ?? '');
        }, 360000, 500);
    }

    protected function graphqlJoin(string $query, array $variables): array
    {
        return $this->graphqlJoinAs(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $query, $variables);
    }

    protected function graphqlJoinWithKey(string $query, array $variables, string $key): array
    {
        return $this->graphqlJoinAs([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $key,
        ], $query, $variables);
    }

    /**
     * @param array<string, string> $headers
     */
    protected function graphqlJoinAs(array $headers, string $query, array $variables): array
    {
        return $this->client->call(Client::METHOD_POST, '/graphql', $headers, [
            'query' => $query,
            'variables' => $variables,
        ]);
    }

    protected function joinListQuery(): string
    {
        return $this->getQuery($this->isTablesDB() ? self::GET_ROWS : self::GET_DOCUMENTS);
    }

    protected function joinGetQuery(): string
    {
        return $this->getQuery($this->isTablesDB() ? self::GET_ROW : self::GET_DOCUMENT);
    }

    protected function joinListField(): string
    {
        return $this->isTablesDB() ? 'tablesDBListRows' : 'databasesListDocuments';
    }

    protected function joinGetField(): string
    {
        return $this->isTablesDB() ? 'tablesDBGetRow' : 'databasesGetDocument';
    }

    protected function joinItemsKey(): string
    {
        return $this->isTablesDB() ? 'rows' : 'documents';
    }

    protected function joinListVariables(string $databaseId, string $containerId, array $queries): array
    {
        return [
            'databaseId' => $databaseId,
            $this->joinContainerIdParam() => $containerId,
            'queries' => $queries,
        ];
    }

    protected function joinGetVariables(string $databaseId, string $containerId, string $recordId, array $queries): array
    {
        return [
            'databaseId' => $databaseId,
            $this->joinContainerIdParam() => $containerId,
            $this->joinRecordIdParam() => $recordId,
            'queries' => $queries,
        ];
    }

    protected function joinListRecords(array $result): array
    {
        return $result['body']['data'][$this->joinListField()][$this->joinItemsKey()] ?? [];
    }

    protected function joinGetRecord(array $result): array
    {
        $record = $result['body']['data'][$this->joinGetField()] ?? [];

        return \is_array($record) ? $record : [];
    }

    protected function decodeJoinData(array $record): array
    {
        if (!isset($record['data']) || !\is_string($record['data'])) {
            return [];
        }

        $decoded = \json_decode($record['data'], true);

        return \is_array($decoded) ? $decoded : [];
    }

    protected function joinEncodedBody(array $result): string
    {
        return (string) \json_encode($result['body']);
    }

    protected function setupJoinPermissionsFixture(): array
    {
        $cacheKey = ($this->getProject()['$id'] ?? 'default') . ':' . $this->graphqlApi;
        if (!empty(self::$joinPermissionsCache[$cacheKey])) {
            return self::$joinPermissionsCache[$cacheKey];
        }

        $userId = $this->getUser()['$id'];
        $suffix = Id::unique();
        $serverHeaders = $this->joinServerHeaders();

        $database = $this->client->call(Client::METHOD_POST, $this->joinApiBase(), $serverHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'jpGraphQL' . $suffix,
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $customers = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpCustomers' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $customers['headers']['status-code']);
        $customersId = $customers['body']['$id'];

        $orders = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpOrders' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $orders['headers']['status-code']);
        $ordersId = $orders['body']['$id'];

        $userOrders = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpUserOrders' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $userOrders['headers']['status-code']);
        $userOrdersId = $userOrders['body']['$id'];

        $profiles = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpProfiles' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $profiles['headers']['status-code']);
        $profilesId = $profiles['body']['$id'];

        $private = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpPrivate' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [],
        ]);
        $this->assertSame(201, $private['headers']['status-code']);
        $privateId = $private['body']['$id'];

        $this->createJoinAttribute($databaseId, $customersId, 'string', [
            'key' => 'name',
            'size' => 64,
            'required' => true,
        ]);
        foreach ([$ordersId, $userOrdersId] as $orderContainerId) {
            $this->createJoinAttribute($databaseId, $orderContainerId, 'string', [
                'key' => 'customerId',
                'size' => 36,
                'required' => false,
            ]);
            $this->createJoinAttribute($databaseId, $orderContainerId, 'integer', [
                'key' => 'amount',
                'required' => false,
            ]);
        }
        $this->createJoinAttribute($databaseId, $profilesId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $profilesId, 'string', [
            'key' => 'tier',
            'size' => 32,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $privateId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $privateId, 'string', [
            'key' => 'secret',
            'size' => 128,
            'required' => false,
        ]);

        $this->waitForJoinAttribute($databaseId, $customersId, 'name');
        foreach ([$ordersId, $userOrdersId] as $orderContainerId) {
            $this->waitForJoinAttribute($databaseId, $orderContainerId, 'customerId');
            $this->waitForJoinAttribute($databaseId, $orderContainerId, 'amount');
        }
        $this->waitForJoinAttribute($databaseId, $profilesId, 'customerId');
        $this->waitForJoinAttribute($databaseId, $profilesId, 'tier');
        $this->waitForJoinAttribute($databaseId, $privateId, 'customerId');
        $this->waitForJoinAttribute($databaseId, $privateId, 'secret');

        $alice = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Alice'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertSame(201, $alice['headers']['status-code']);
        $aliceId = $alice['body']['$id'];

        $carol = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Carol'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertSame(201, $carol['headers']['status-code']);

        $dora = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Dora'],
            'permissions' => [],
        ]);
        $this->assertSame(201, $dora['headers']['status-code']);
        $doraId = $dora['body']['$id'];

        foreach ([$ordersId, $userOrdersId] as $orderContainerId) {
            foreach ([
                [['customerId' => $aliceId, 'amount' => 100], Permission::read(Role::user($userId))],
                [['customerId' => $aliceId, 'amount' => 9999], Permission::read(Role::user('other-join-perm-user'))],
                [['amount' => 8888], Permission::read(Role::user('other-join-perm-user'))],
            ] as [$order, $permission]) {
                $created = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $orderContainerId), $serverHeaders, [
                    $this->joinRecordIdParam() => Id::unique(),
                    'data' => $order,
                    'permissions' => [$permission],
                ]);
                $this->assertSame(201, $created['headers']['status-code']);
            }
        }

        $profile = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $profilesId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $aliceId,
                'tier' => 'gold',
            ],
            'permissions' => [],
        ]);
        $this->assertSame(201, $profile['headers']['status-code']);

        $privateRow = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $privateId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $aliceId,
                'secret' => 'classified-join-data',
            ],
        ]);
        $this->assertSame(201, $privateRow['headers']['status-code']);

        $ownedRow = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $privateId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $aliceId,
                'secret' => 'owned-join-data',
            ],
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertSame(201, $ownedRow['headers']['status-code']);

        $selfJoin = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpSelfJoin' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $selfJoin['headers']['status-code']);
        $selfJoinId = $selfJoin['body']['$id'];

        $dsOffSource = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpDsOffSource' . $suffix,
            $this->joinSecurityParam() => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $dsOffSource['headers']['status-code']);
        $dsOffSourceId = $dsOffSource['body']['$id'];

        $dsOffJoined = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpDsOffJoined' . $suffix,
            $this->joinSecurityParam() => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $dsOffJoined['headers']['status-code']);
        $dsOffJoinedId = $dsOffJoined['body']['$id'];

        $dsOffDenied = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jpDsOffDenied' . $suffix,
            $this->joinSecurityParam() => false,
            'permissions' => [],
        ]);
        $this->assertSame(201, $dsOffDenied['headers']['status-code']);
        $dsOffDeniedId = $dsOffDenied['body']['$id'];

        $this->createJoinAttribute($databaseId, $selfJoinId, 'string', [
            'key' => 'payload',
            'size' => 128,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $selfJoinId, 'string', [
            'key' => 'code',
            'size' => 128,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $selfJoinId, 'string', [
            'key' => 'tag',
            'size' => 32,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $dsOffSourceId, 'string', [
            'key' => 'name',
            'size' => 64,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $dsOffJoinedId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $dsOffJoinedId, 'string', [
            'key' => 'secret',
            'size' => 128,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $dsOffDeniedId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $dsOffDeniedId, 'string', [
            'key' => 'secret',
            'size' => 128,
            'required' => false,
        ]);

        $this->waitForJoinAttribute($databaseId, $selfJoinId, 'payload');
        $this->waitForJoinAttribute($databaseId, $selfJoinId, 'code');
        $this->waitForJoinAttribute($databaseId, $selfJoinId, 'tag');
        $this->waitForJoinAttribute($databaseId, $dsOffSourceId, 'name');
        $this->waitForJoinAttribute($databaseId, $dsOffJoinedId, 'customerId');
        $this->waitForJoinAttribute($databaseId, $dsOffJoinedId, 'secret');
        $this->waitForJoinAttribute($databaseId, $dsOffDeniedId, 'customerId');
        $this->waitForJoinAttribute($databaseId, $dsOffDeniedId, 'secret');

        $openSelf = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $selfJoinId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'payload' => 'open-payload',
                'code' => 'open-code',
                'tag' => 'shared',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertSame(201, $openSelf['headers']['status-code']);

        $secretSelf = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $selfJoinId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'payload' => 'classified-join-data',
                'code' => 'classified-join-data',
                'tag' => 'shared',
            ],
            'permissions' => [
                Permission::read(Role::user('other-join-perm-user')),
            ],
        ]);
        $this->assertSame(201, $secretSelf['headers']['status-code']);

        $dsOffRow = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $dsOffSourceId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Alice'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertSame(201, $dsOffRow['headers']['status-code']);
        $dsOffRowId = $dsOffRow['body']['$id'];

        $dsOffVisible = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $dsOffJoinedId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $dsOffRowId,
                'secret' => 'classified-join-data',
            ],
            'permissions' => [
                Permission::read(Role::user('other-join-perm-user')),
            ],
        ]);
        $this->assertSame(201, $dsOffVisible['headers']['status-code']);

        $dsOffHidden = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $dsOffDeniedId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $dsOffRowId,
                'secret' => 'classified-join-data',
            ],
            'permissions' => [
                Permission::read(Role::user('other-join-perm-user')),
            ],
        ]);
        $this->assertSame(201, $dsOffHidden['headers']['status-code']);

        self::$joinPermissionsCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'customersId' => $customersId,
            'ordersId' => $ordersId,
            'userOrdersId' => $userOrdersId,
            'profilesId' => $profilesId,
            'privateId' => $privateId,
            'aliceId' => $aliceId,
            'doraId' => $doraId,
            'selfJoinId' => $selfJoinId,
            'dsOffSourceId' => $dsOffSourceId,
            'dsOffJoinedId' => $dsOffJoinedId,
            'dsOffDeniedId' => $dsOffDeniedId,
            'dsOffRowId' => $dsOffRowId,
        ];

        return self::$joinPermissionsCache[$cacheKey];
    }

    /**
     * @param list<array<string, mixed>> $rows
     * @return list<mixed> Each row's joined value, without the rows the join left without one.
     */
    protected function joinPermissionValues(array $rows, string $alias, string $attribute): array
    {
        $values = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $value = $decoded[$alias . '.' . $attribute] ?? $decoded[$attribute] ?? null;
            if ($value !== null && $value !== '') {
                $values[] = $value;
            }
        }

        return $values;
    }

    /**
     * @param list<mixed> $values
     * @return list<mixed>
     */
    protected function joinPermissionSorted(array $values): array
    {
        \sort($values);

        return \array_values($values);
    }

    protected function joinPermissionTotal(array $result): int
    {
        return (int) ($result['body']['data'][$this->joinListField()]['total'] ?? -1);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinKeepsMainRowsReadableThroughTheCollection(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $plain = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::select(['name'])->toString(),
        ]));
        $joined = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['profilesId'], 'prof', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'prof.tier'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $plain['body']);
        $this->assertArrayNotHasKey('errors', $joined['body']);
        $plainRows = $this->joinListRecords($plain);
        $joinedRows = $this->joinListRecords($joined);
        $plainIds = \array_column($plainRows, '_id');

        $this->assertContains($data['doraId'], $plainIds, 'a row without document permissions is readable through the collection grant');
        $this->assertSame($this->joinPermissionSorted($plainIds), $this->joinPermissionSorted(\array_column($joinedRows, '_id')), 'a left join adds columns, it must not change which customers are listed');
        $this->assertSame($this->joinPermissionTotal($plain), $this->joinPermissionTotal($joined));
        $this->assertSame(\count($plainRows), $this->joinPermissionTotal($joined));
        $this->assertSame(['gold'], $this->joinPermissionValues($joinedRows, 'prof', 'tier'), 'the joined profile has no document permissions either and is readable through its collection grant');
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testListJoinPerUserTableReturnsOnlyRowsTheCallerCanRead(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::join($data['privateId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.secret'])->toString(),
        ]));
        $direct = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['privateId'], [
            Query::equal('customerId', [$data['aliceId']])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body'], 'a document-security collection without collection-level read is listable, so it is joinable');
        $this->assertArrayNotHasKey('errors', $direct['body']);
        $secrets = $this->joinPermissionValues($this->joinListRecords($result), 'rev', 'secret');
        $directSecrets = \array_column(\array_map($this->decodeJoinData(...), $this->joinListRecords($direct)), 'secret');

        $this->assertSame($this->joinPermissionSorted($directSecrets), $this->joinPermissionSorted($secrets), 'the join returns exactly the rows listing the collection returns');

        if ($this->getSide() === 'client') {
            $this->assertSame(['owned-join-data'], $secrets);
            $this->assertStringNotContainsString('classified-join-data', $this->joinEncodedBody($result));
        } else {
            $this->assertSame(['classified-join-data', 'owned-join-data'], $this->joinPermissionSorted($secrets));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testGetJoinPerUserTableReturnsOnlyTheRowTheCallerCanRead(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['customersId'], $data['aliceId'], [
            Query::join($data['privateId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.secret'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $record = $this->joinGetRecord($result);
        $this->assertSame($data['aliceId'], $record['_id']);
        $decoded = $this->decodeJoinData($record);
        $secret = $decoded['rev.secret'] ?? $decoded['secret'] ?? null;

        if ($this->getSide() === 'client') {
            $this->assertSame('owned-join-data', $secret);
            $this->assertStringNotContainsString('classified-join-data', $this->joinEncodedBody($result));
        } else {
            $this->assertContains($secret, ['classified-join-data', 'owned-join-data']);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testListFullOuterJoinOmitsUnauthorizedAmounts(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::fullOuterJoin($data['userOrdersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
            if ($amount !== null && $amount !== '') {
                $amounts[] = (int) $amount;
            }
        }

        $encoded = $this->joinEncodedBody($result);
        if ($this->getSide() === 'client') {
            $this->assertContains(100, $amounts);
            $this->assertNotContains(9999, $amounts);
            $this->assertNotContains(8888, $amounts);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertContains(100, $amounts);
            $this->assertContains(9999, $amounts);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testSelectJoinColumnOmitsSecretValues(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['userOrdersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
            if ($amount !== null && $amount !== '') {
                $amounts[] = (int) $amount;
            }
        }

        $encoded = $this->joinEncodedBody($result);
        if ($this->getSide() === 'client') {
            $this->assertContains(100, $amounts);
            $this->assertNotContains(9999, $amounts);
            $this->assertNotContains(8888, $amounts);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertContains(100, $amounts);
            $this->assertContains(9999, $amounts);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testGetSelectJoinColumnOmitsSecretValues(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['customersId'], $data['aliceId'], [
            Query::leftJoin($data['userOrdersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $record = $this->joinGetRecord($result);
        $this->assertSame($data['aliceId'], $record['_id']);
        $decoded = $this->decodeJoinData($record);
        $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
        $encoded = $this->joinEncodedBody($result);

        if ($this->getSide() === 'client') {
            $this->assertSame(100, (int) $amount);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertContains((int) $amount, [100, 9999]);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testListJoinApiKeyBypassesTablePermissions(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoinWithKey($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::join($data['privateId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.secret'])->toString(),
        ]), $this->getProject()['apiKey']);

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $this->assertNotEmpty($rows);
        $secrets = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $secret = $decoded['rev.secret'] ?? $decoded['secret'] ?? null;
            if ($secret !== null && $secret !== '') {
                $secrets[] = $secret;
            }
        }
        $this->assertContains('classified-join-data', $secrets);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testListRightJoinOmitsUnauthorizedAmounts(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::rightJoin($data['userOrdersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
            if ($amount !== null && $amount !== '') {
                $amounts[] = (int) $amount;
            }
        }

        $encoded = $this->joinEncodedBody($result);
        if ($this->getSide() === 'client') {
            $this->assertContains(100, $amounts);
            $this->assertNotContains(9999, $amounts);
            $this->assertNotContains(8888, $amounts);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertContains(100, $amounts);
            $this->assertContains(9999, $amounts);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testGetRightJoinOmitsUnauthorizedAmounts(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['customersId'], $data['aliceId'], [
            Query::rightJoin($data['userOrdersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $record = $this->joinGetRecord($result);
        $this->assertSame($data['aliceId'], $record['_id']);
        $decoded = $this->decodeJoinData($record);
        $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
        $encoded = $this->joinEncodedBody($result);

        if ($this->getSide() === 'client') {
            $this->assertSame(100, (int) $amount);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertContains((int) $amount, [100, 9999]);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testListCrossJoinDoesNotLeakSecretRows(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::crossJoin($data['userOrdersId'], 'rev')->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
            if ($amount !== null && $amount !== '') {
                $amounts[] = (int) $amount;
            }
        }

        $encoded = $this->joinEncodedBody($result);
        if ($this->getSide() === 'client') {
            $this->assertNotEmpty($amounts);
            foreach ($amounts as $amount) {
                $this->assertSame(100, $amount);
            }
            $this->assertNotContains(9999, $amounts);
            $this->assertNotContains(8888, $amounts);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertContains(100, $amounts);
            $this->assertContains(9999, $amounts);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testDocumentSecurityOffHonorsCollectionRead(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['dsOffSourceId'], [
            Query::leftJoin($data['dsOffJoinedId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.secret'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $this->assertNotEmpty($rows);
        $secrets = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $secret = $decoded['rev.secret'] ?? $decoded['secret'] ?? null;
            if ($secret !== null && $secret !== '') {
                $secrets[] = $secret;
            }
        }
        $encoded = $this->joinEncodedBody($result);
        $this->assertContains('classified-join-data', $secrets);
        $this->assertStringContainsString('classified-join-data', $encoded);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testDocumentSecurityOffCollectionDeny(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();
        $queries = fn (string $joinedId): array => [
            Query::join($joinedId, 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.secret'])->toString(),
        ];

        $readable = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['dsOffSourceId'], $queries($data['dsOffJoinedId'])));
        $this->assertArrayNotHasKey('errors', $readable['body'], 'the same join to a collection the caller can list must succeed');
        $this->assertContains('classified-join-data', $this->joinPermissionValues($this->joinListRecords($readable), 'rev', 'secret'));

        $listed = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['dsOffSourceId'], $queries($data['dsOffDeniedId'])));
        $got = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['dsOffSourceId'], $data['dsOffRowId'], $queries($data['dsOffDeniedId'])));

        if ($this->getSide() === 'client') {
            $resource = $this->isTablesDB() ? 'Table' : 'Collection';
            foreach ([$listed, $got] as $result) {
                $this->assertArrayHasKey('errors', $result['body']);
                $this->assertSame("{$resource} with the requested ID '{$data['dsOffDeniedId']}' could not be found.", $result['body']['errors'][0]['message'] ?? null, 'a collection without collection-level read and without document security is refused as if it did not exist');
                $this->assertStringNotContainsString('classified-join-data', $this->joinEncodedBody($result));
            }
        } else {
            $this->assertArrayNotHasKey('errors', $listed['body']);
            $this->assertContains('classified-join-data', $this->joinPermissionValues($this->joinListRecords($listed), 'rev', 'secret'));
            $this->assertArrayNotHasKey('errors', $got['body']);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinByInternalTableNameIsNotFound(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();
        $readable = $this->internalTableName($data['databaseId'], $data['ordersId']);
        $unreadable = $this->internalTableName($data['databaseId'], $data['dsOffDeniedId']);
        $unknown = $this->missingInternalTableName($readable);
        $resource = $this->isTablesDB() ? 'Table' : 'Collection';
        $queries = fn (string $joined): array => [
            Query::join($joined, 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.$id'])->toString(),
        ];

        foreach ($this->joinCallers() as $caller => $headers) {
            $byPublicId = $this->graphqlJoinAs($headers, $this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], $queries($data['ordersId'])));
            $this->assertArrayNotHasKey('errors', $byPublicId['body'], "{$caller}: a join by the public ID of a readable collection succeeds");

            foreach ([$readable, $unreadable, $unknown] as $joined) {
                $reads = [
                    'list' => $this->graphqlJoinAs($headers, $this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], $queries($joined))),
                    'get' => $this->graphqlJoinAs($headers, $this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['customersId'], $data['aliceId'], $queries($joined))),
                ];

                foreach ($reads as $read => $result) {
                    $this->assertArrayHasKey('errors', $result['body'], "{$caller} {$read} of {$joined}: a table name is not a public ID");
                    $this->assertSame("{$resource} with the requested ID '{$joined}' could not be found.", $result['body']['errors'][0]['message'] ?? null, "{$caller} {$read} of {$joined}: the refusal is the same whether or not the table exists");
                    $this->assertStringNotContainsString('classified-join-data', $this->joinEncodedBody($result));
                }
            }
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testSelfJoinDoesNotLeakOtherRow(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['selfJoinId'], [
            Query::join($data['selfJoinId'], 'peer', [Query::on('tag', 'tag')])->toString(),
            Query::select(['payload', 'code', 'peer.payload', 'peer.code'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $this->assertNotEmpty($rows);
        $pairs = \array_map(function (array $row): array {
            $decoded = $this->decodeJoinData($row);

            return [$decoded['payload'] ?? null, $decoded['peer.payload'] ?? null];
        }, $rows);

        if ($this->getSide() === 'client') {
            $this->assertSame([['open-payload', 'open-payload']], $pairs, 'the only pair the caller can read is the open row with itself');
            $this->assertStringNotContainsString('classified-join-data', $this->joinEncodedBody($result));
        } else {
            $this->assertContains(['open-payload', 'classified-join-data'], $pairs, 'the self join pairs different rows');
            $this->assertContains(['classified-join-data', 'open-payload'], $pairs);
            $this->assertCount(4, $pairs, 'two rows sharing a tag pair with each other and with themselves');
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testGetFullOuterJoinOmitsUnauthorizedAmounts(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $result = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['customersId'], $data['aliceId'], [
            Query::fullOuterJoin($data['userOrdersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $record = $this->joinGetRecord($result);
        $this->assertSame($data['aliceId'], $record['_id']);
        $decoded = $this->decodeJoinData($record);
        $amount = $decoded['rev.amount'] ?? $decoded['amount'] ?? null;
        $encoded = $this->joinEncodedBody($result);

        if ($this->getSide() === 'client') {
            $this->assertTrue(
                $amount === null || $amount === '' || (int) $amount === 100,
                'unmatched or unauthorized FOJ amount must be nullish or the authorized 100'
            );
            $this->assertNotSame(9999, \is_numeric($amount) ? (int) $amount : $amount);
            $this->assertNotSame(8888, \is_numeric($amount) ? (int) $amount : $amount);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 9999));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8888));
            $this->assertStringNotContainsString('classified-join-data', $encoded);
        } else {
            $this->assertTrue($amount === null || $amount === '' || \in_array((int) $amount, [100, 9999], true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testListInnerJoinShowsEveryOrderListingOrdersShows(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();

        $joined = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::join($data['ordersId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.amount'])->toString(),
        ]));
        $direct = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['ordersId'], [
            Query::equal('customerId', [$data['aliceId']])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $joined['body']);
        $this->assertArrayNotHasKey('errors', $direct['body']);
        $rows = $this->joinListRecords($joined);
        $amounts = \array_map('intval', $this->joinPermissionValues($rows, 'rev', 'amount'));
        $directAmounts = \array_map('intval', \array_column(\array_map($this->decodeJoinData(...), $this->joinListRecords($direct)), 'amount'));

        $this->assertSame([100, 9999], $this->joinPermissionSorted($directAmounts), 'the collection grants read, so listing it shows every order whatever its document permissions');
        $this->assertSame($this->joinPermissionSorted($directAmounts), $this->joinPermissionSorted($amounts), 'the join shows exactly the orders listing the collection shows');
        $this->assertSame(\count($rows), $this->joinPermissionTotal($joined));
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testApiKeyWithDocumentScopesJoinsAnyTableOfTheProject(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinPermissionsFixture();
        $variables = $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::join($data['privateId'], 'rev', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'rev.secret'])->toString(),
        ]);

        $reader = $this->getNewKey(['databases.read', 'tables.read', 'collections.read', 'documents.read', 'rows.read']);
        $joined = $this->graphqlJoinWithKey($this->joinListQuery(), $variables, $reader);

        $this->assertArrayNotHasKey('errors', $joined['body'], 'an API key is privileged across its project, so it joins a table no user may read');
        $this->assertSame(
            ['classified-join-data', 'owned-join-data'],
            $this->joinPermissionSorted($this->joinPermissionValues($this->joinListRecords($joined), 'rev', 'secret')),
        );

        $unscoped = $this->getNewKey(['databases.read', 'tables.read', 'collections.read']);
        $refused = $this->graphqlJoinWithKey($this->joinListQuery(), $variables, $unscoped);

        $this->assertArrayHasKey('errors', $refused['body']);
        $this->assertStringContainsString('missing scopes', (string) ($refused['body']['errors'][0]['message'] ?? ''), 'without the read scope the endpoint refuses the key before it reads the query');
        $this->assertStringNotContainsString('classified-join-data', $this->joinEncodedBody($refused));
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testDisabledJoinsInOneRequestNameTheirOwnResource(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }
        if ($this->isTablesDB() || $this->getSide() !== 'client') {
            $this->markTestSkipped('The request lists through both APIs, so it runs once, in the legacy client class');
        }

        $collections = $this->createCustomerWithOrder(false);
        $tables = $this->createCustomerWithOrder(true);
        $joins = fn (array $fixture): array => [
            Query::join($fixture['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.item'])->toString(),
        ];
        $query = 'query listBoth($collectionDatabaseId: String!, $collectionId: String!, $collectionQueries: [String!], $tableDatabaseId: String!, $tableId: String!, $tableQueries: [String!]) {
            databasesListDocuments(databaseId: $collectionDatabaseId, collectionId: $collectionId, queries: $collectionQueries) {
                documents {
                    _id
                    data
                }
            }
            tablesDBListRows(databaseId: $tableDatabaseId, tableId: $tableId, queries: $tableQueries) {
                rows {
                    _id
                    data
                }
            }
        }';
        $variables = [
            'collectionDatabaseId' => $collections['databaseId'],
            'collectionId' => $collections['customersId'],
            'collectionQueries' => $joins($collections),
            'tableDatabaseId' => $tables['databaseId'],
            'tableId' => $tables['customersId'],
            'tableQueries' => $joins($tables),
        ];

        $enabled = $this->graphqlJoin($query, $variables);
        $this->assertArrayNotHasKey('errors', $enabled['body'], 'both joins succeed while the joined collection and table are enabled');
        $this->assertSame(['Lamp'], $this->joinPermissionValues($enabled['body']['data']['databasesListDocuments']['documents'] ?? [], 'ord', 'item'));
        $this->assertSame(['Lamp'], $this->joinPermissionValues($enabled['body']['data']['tablesDBListRows']['rows'] ?? [], 'ord', 'item'));

        foreach ([[false, $collections], [true, $tables]] as [$tablesDB, $fixture]) {
            $api = $this->joinApi($tablesDB);
            $disabled = $this->client->call(Client::METHOD_PUT, "{$api['api']}/{$fixture['databaseId']}/{$api['containers']}/{$fixture['ordersId']}", $this->joinServerHeaders(), [
                'enabled' => false,
                $api['security'] => true,
            ]);
            $this->assertSame(200, $disabled['headers']['status-code']);
            $this->assertFalse($disabled['body']['enabled']);
        }

        $refused = $this->graphqlJoin($query, $variables);
        $this->assertArrayHasKey('errors', $refused['body']);
        $messages = [];
        foreach ($refused['body']['errors'] as $error) {
            $messages[$error['path'][0] ?? ''] = $error['message'] ?? null;
        }
        \ksort($messages);

        $this->assertSame([
            'databasesListDocuments' => "Collection with the requested ID '{$collections['ordersId']}' could not be found.",
            'tablesDBListRows' => "Table with the requested ID '{$tables['ordersId']}' could not be found.",
        ], $messages, 'each field is refused with the not-found type of its own API, naming its own joined resource');
    }

    /**
     * @return array<string, array<string, string>> Request headers of a guest, a signed-in user and an API key
     */
    private function joinCallers(): array
    {
        $guest = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        return [
            'guest' => $guest,
            'user' => [
                ...$guest,
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $this->getUser()['session'],
            ],
            'key' => [
                ...$guest,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
        ];
    }

    /**
     * @return array{api: string, containers: string, containerId: string, security: string, schema: string, records: string, recordId: string}
     */
    private function joinApi(bool $tablesDB): array
    {
        return $tablesDB
            ? ['api' => '/tablesdb', 'containers' => 'tables', 'containerId' => 'tableId', 'security' => 'rowSecurity', 'schema' => 'columns', 'records' => 'rows', 'recordId' => 'rowId']
            : ['api' => '/databases', 'containers' => 'collections', 'containerId' => 'collectionId', 'security' => 'documentSecurity', 'schema' => 'attributes', 'records' => 'documents', 'recordId' => 'documentId'];
    }

    /**
     * @return array{databaseId: string, customersId: string, ordersId: string}
     */
    private function createCustomerWithOrder(bool $tablesDB): array
    {
        $api = $this->joinApi($tablesDB);
        $serverHeaders = $this->joinServerHeaders();

        $database = $this->client->call(Client::METHOD_POST, $api['api'], $serverHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'jpDisabledJoin',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $containerIds = [];
        $containerUrls = [];
        foreach (['customers' => ['name'], 'orders' => ['customerId', 'item']] as $key => $attributes) {
            $container = $this->client->call(Client::METHOD_POST, "{$api['api']}/{$databaseId}/{$api['containers']}", $serverHeaders, [
                $api['containerId'] => Id::unique(),
                'name' => 'jpDisabled' . \ucfirst($key),
                $api['security'] => true,
                'permissions' => [
                    Permission::read(Role::any()),
                    Permission::create(Role::any()),
                ],
            ]);
            $this->assertSame(201, $container['headers']['status-code']);
            $containerIds[$key] = $container['body']['$id'];
            $containerUrls[$key] = "{$api['api']}/{$databaseId}/{$api['containers']}/{$container['body']['$id']}";

            foreach ($attributes as $attribute) {
                $created = $this->client->call(Client::METHOD_POST, "{$containerUrls[$key]}/{$api['schema']}/string", $serverHeaders, [
                    'key' => $attribute,
                    'size' => 64,
                    'required' => true,
                ]);
                $this->assertSame(202, $created['headers']['status-code']);
            }
            foreach ($attributes as $attribute) {
                $this->assertEventually(function () use ($containerUrls, $key, $api, $attribute, $serverHeaders) {
                    $status = $this->client->call(Client::METHOD_GET, "{$containerUrls[$key]}/{$api['schema']}/{$attribute}", $serverHeaders);
                    $this->assertSame(200, $status['headers']['status-code']);
                    $this->assertSame('available', $status['body']['status'] ?? '');
                }, 360000, 500);
            }
        }

        $customer = $this->client->call(Client::METHOD_POST, "{$containerUrls['customers']}/{$api['records']}", $serverHeaders, [
            $api['recordId'] => Id::unique(),
            'data' => ['name' => 'Alice'],
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertSame(201, $customer['headers']['status-code']);

        $order = $this->client->call(Client::METHOD_POST, "{$containerUrls['orders']}/{$api['records']}", $serverHeaders, [
            $api['recordId'] => Id::unique(),
            'data' => ['customerId' => $customer['body']['$id'], 'item' => 'Lamp'],
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertSame(201, $order['headers']['status-code']);

        return [
            'databaseId' => $databaseId,
            'customersId' => $containerIds['customers'],
            'ordersId' => $containerIds['orders'],
        ];
    }

    private static array $joinComboCache = [];

    private static array $joinHardcoreCache = [];

    protected function setupJoinComboFixture(): array
    {
        $cacheKey = ($this->getProject()['$id'] ?? 'default') . ':' . $this->graphqlApi;
        if (!empty(self::$joinComboCache[$cacheKey])) {
            return self::$joinComboCache[$cacheKey];
        }

        $userId = $this->getUser()['$id'];
        $suffix = Id::unique();
        $serverHeaders = $this->joinServerHeaders();

        $database = $this->client->call(Client::METHOD_POST, $this->joinApiBase(), $serverHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'jcGraphQL' . $suffix,
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $customers = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jcCustomers' . $suffix,
            $this->joinSecurityParam() => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $customers['headers']['status-code']);
        $customersId = $customers['body']['$id'];

        $public = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jcPublic' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $public['headers']['status-code']);
        $publicId = $public['body']['$id'];

        $secret = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $serverHeaders, [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => 'jcSecret' . $suffix,
            $this->joinSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertSame(201, $secret['headers']['status-code']);
        $secretId = $secret['body']['$id'];

        $this->createJoinAttribute($databaseId, $customersId, 'string', [
            'key' => 'name',
            'size' => 64,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $publicId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $publicId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretId, 'string', [
            'key' => 'secret',
            'size' => 128,
            'required' => false,
        ]);

        $this->waitForJoinAttribute($databaseId, $customersId, 'name');
        $this->waitForJoinAttribute($databaseId, $publicId, 'customerId');
        $this->waitForJoinAttribute($databaseId, $publicId, 'amount');
        $this->waitForJoinAttribute($databaseId, $secretId, 'customerId');
        $this->waitForJoinAttribute($databaseId, $secretId, 'amount');
        $this->waitForJoinAttribute($databaseId, $secretId, 'secret');

        $alice = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Alice'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertSame(201, $alice['headers']['status-code']);
        $aliceId = $alice['body']['$id'];

        $carol = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Carol'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertSame(201, $carol['headers']['status-code']);
        $carolId = $carol['body']['$id'];

        $publicRow = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $publicId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $aliceId,
                'amount' => 313,
            ],
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertSame(201, $publicRow['headers']['status-code']);

        $secretRow = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $secretId), $serverHeaders, [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => [
                'customerId' => $aliceId,
                'amount' => 777,
                'secret' => 'combo-secret-alpha',
            ],
            'permissions' => [
                Permission::read(Role::user('combo-hidden')),
            ],
        ]);
        $this->assertSame(201, $secretRow['headers']['status-code']);

        self::$joinComboCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'customersId' => $customersId,
            'publicId' => $publicId,
            'secretId' => $secretId,
            'aliceId' => $aliceId,
            'carolId' => $carolId,
        ];

        return self::$joinComboCache[$cacheKey];
    }

    /**
     * @return list<string>
     */
    protected function joinComboLeftAndInnerQueries(array $data, array $extra = []): array
    {
        return [
            Query::leftJoin($data['secretId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['publicId'], 'pub', [Query::on('$id', 'customerId')])->toString(),
            ...$extra,
        ];
    }

    /**
     * @param array<int, array<string, mixed>> $rows
     * @return list<int>
     */
    protected function joinComboAmounts(array $rows): array
    {
        $amounts = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            foreach ($decoded as $key => $value) {
                if (($key === 'amount' || \str_ends_with((string) $key, '.amount')) && $value !== null && $value !== '') {
                    $amounts[] = (int) $value;
                }
            }
        }

        return $amounts;
    }

    protected function encodedJsonContainsScalar(string $encoded, int $needle): bool
    {
        $decoded = \json_decode($encoded, true);
        if (!\is_array($decoded)) {
            return false;
        }

        return $this->jsonContainsScalar($decoded, $needle);
    }

    protected function jsonContainsScalar(mixed $value, int $needle, string|int|null $key = null): bool
    {
        if (\is_int($value) || \is_float($value) || (\is_string($value) && \is_numeric($value))) {
            if ($this->isIgnoredJoinSecretKey($key)) {
                return false;
            }

            return (int) $value === $needle;
        }

        if (\is_string($value)) {
            $decoded = \json_decode($value, true);
            if (\is_array($decoded)) {
                return $this->jsonContainsScalar($decoded, $needle);
            }

            return false;
        }

        if (!\is_array($value)) {
            return false;
        }

        foreach ($value as $childKey => $child) {
            if ($this->jsonContainsScalar($child, $needle, $childKey)) {
                return true;
            }
        }

        return false;
    }

    protected function isIgnoredJoinSecretKey(string|int|null $key): bool
    {
        $name = \is_string($key) && \str_contains($key, '.')
            ? \substr($key, (int) \strrpos($key, '.') + 1)
            : $key;

        return \in_array($name, [
            '$id',
            '$sequence',
            '$createdAt',
            '$updatedAt',
            '$tenant',
            '$collection',
            '$distance',
            '$deletedAt',
            '$internalId',
            '$skipPermissionsUpdate',
        ], true);
    }

    /**
     * @param array<int, array<string, mixed>> $rows
     */
    protected function assertJoinComboClientHidden(array $result, array $rows, array $amounts): void
    {
        $encoded = $this->joinEncodedBody($result);
        $this->assertStringNotContainsString('combo-secret-alpha', $encoded);
        $this->assertStringNotContainsString('user:combo-hidden', $encoded);
        $this->assertSame(false, \in_array(777, $amounts, true));
        $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 777));

        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $decodedEncoded = (string) \json_encode($decoded);
            $this->assertStringNotContainsString('combo-secret-alpha', $decodedEncoded);
            $this->assertStringNotContainsString('user:combo-hidden', $decodedEncoded);
            $this->assertSame(false, \in_array('combo-secret-alpha', $decoded, true));
            $this->assertSame(false, $this->jsonContainsScalar($decoded, 777));

            $permissions = $row['_permissions'] ?? [];
            $permissionsEncoded = (string) \json_encode($permissions);
            $this->assertStringNotContainsString('combo-secret-alpha', $permissionsEncoded);
            $this->assertStringNotContainsString('user:combo-hidden', $permissionsEncoded);

            $decodedPermissions = $decoded['sec.$permissions'] ?? $decoded['$permissions'] ?? [];
            $decodedPermissionsEncoded = (string) \json_encode($decodedPermissions);
            $this->assertStringNotContainsString('user:combo-hidden', $decodedPermissionsEncoded);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinComboListLeftAndInnerOmitsSecret(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinComboFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], $this->joinComboLeftAndInnerQueries($data, [
            Query::select(['name', 'pub.amount', 'sec.amount', 'sec.secret'])->toString(),
        ])));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = $this->joinComboAmounts($rows);

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertJoinComboClientHidden($result, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinComboGetLeftAndInnerOmitsSecret(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinComboFixture();

        $result = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($data['databaseId'], $data['customersId'], $data['aliceId'], $this->joinComboLeftAndInnerQueries($data, [
            Query::select(['name', 'pub.amount', 'sec.amount', 'sec.secret'])->toString(),
        ])));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $record = $this->joinGetRecord($result);
        $this->assertSame($data['aliceId'], $record['_id']);
        $amounts = $this->joinComboAmounts([$record]);

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertJoinComboClientHidden($result, [$record], $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinComboListFilterOracleOmitsSecret(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinComboFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], $this->joinComboLeftAndInnerQueries($data, [
            Query::select(['name', 'pub.amount', 'sec.amount', 'sec.secret'])->toString(),
            Query::equal('sec.secret', ['combo-secret-alpha'])->toString(),
            Query::equal('sec.amount', [777])->toString(),
        ])));

        $this->assertSame(200, $result['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = $this->joinComboAmounts($rows);

        if ($this->getSide() === 'client') {
            $this->assertSame(0, \count($rows));
            $this->assertSame(0, (int) ($result['body']['data'][$this->joinListField()]['total'] ?? 0));
            $this->assertJoinComboClientHidden($result, $rows, $amounts);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinComboListSelectPermissionsOmitsRole(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinComboFixture();

        $result = $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($data['databaseId'], $data['customersId'], $this->joinComboLeftAndInnerQueries($data, [
            Query::select(['name', 'pub.amount', 'sec.secret', 'sec.$permissions', 'pub.$permissions'])->toString(),
        ])));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinListRecords($result);
        $amounts = $this->joinComboAmounts($rows);
        $decodedRows = \array_map($this->decodeJoinData(...), $rows);
        $publicRows = \array_values(\array_filter($decodedRows, static fn (array $row): bool => (int) ($row['pub.amount'] ?? 0) === 313));

        $this->assertNotEmpty($publicRows);
        foreach ($publicRows as $row) {
            $this->assertArrayHasKey('pub.$permissions', $row);
            $this->assertSame([Permission::read(Role::user($this->getUser()['$id']))], $row['pub.$permissions'], 'a joined row exposes exactly the permissions a direct read of it exposes');
        }
        $secretPermissions = \array_merge(...\array_map(static fn (array $row): array => (array) ($row['sec.$permissions'] ?? []), $decodedRows));

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertSame([], $secretPermissions, 'the unreadable row is left out of the join, its permissions included');
            $this->assertJoinComboClientHidden($result, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertContains(Permission::read(Role::user('combo-hidden')), $secretPermissions);
        }
    }

    protected function setupJoinHardcoreFixture(): array
    {
        $cacheKey = 'gql-hardcore:' . ($this->getProject()['$id'] ?? 'default') . ':' . $this->graphqlApi;
        if (!empty(self::$joinHardcoreCache[$cacheKey])) {
            return self::$joinHardcoreCache[$cacheKey];
        }

        $suffix = Id::unique();
        $serverHeaders = $this->joinServerHeaders();
        $any = [
            Permission::read(Role::any()),
            Permission::create(Role::any()),
        ];
        $createOnly = [Permission::create(Role::any())];
        $readAny = [Permission::read(Role::any())];
        $hidden = [Permission::read(Role::user('combo-hard-hidden'))];
        $midHidden = [Permission::read(Role::user('jh-mid-hidden'))];

        $database = $this->client->call(Client::METHOD_POST, $this->joinApiBase(), $serverHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'jhGraphQL' . $suffix,
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $customersId = $this->createJoinHardcoreContainer($databaseId, 'jhCustomers' . $suffix, true, $any);
        $ordersId = $this->createJoinHardcoreContainer($databaseId, 'jhOrders' . $suffix, true, $createOnly);
        $midId = $this->createJoinHardcoreContainer($databaseId, 'jhMid' . $suffix, false, $any);
        $secretsId = $this->createJoinHardcoreContainer($databaseId, 'jhSecrets' . $suffix, true, $createOnly);
        $rightId = $this->createJoinHardcoreContainer($databaseId, 'jhRight' . $suffix, true, $any);

        $this->createJoinAttribute($databaseId, $customersId, 'string', [
            'key' => 'name',
            'size' => 64,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $customersId, 'string', [
            'key' => 'code',
            'size' => 32,
            'required' => true,
        ]);
        $this->createJoinAttribute($databaseId, $ordersId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $ordersId, 'string', [
            'key' => 'partnerCode',
            'size' => 32,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $ordersId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $ordersId, 'string', [
            'key' => 'label',
            'size' => 64,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $midId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $midId, 'string', [
            'key' => 'note',
            'size' => 64,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $midId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretsId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretsId, 'string', [
            'key' => 'midId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretsId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretsId, 'string', [
            'key' => 'secret',
            'size' => 128,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $secretsId, 'integer', [
            'key' => 'payload',
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $rightId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->createJoinAttribute($databaseId, $rightId, 'string', [
            'key' => 'tag',
            'size' => 32,
            'required' => false,
        ]);

        foreach ([
            [$customersId, 'name'],
            [$customersId, 'code'],
            [$ordersId, 'customerId'],
            [$ordersId, 'partnerCode'],
            [$ordersId, 'amount'],
            [$ordersId, 'label'],
            [$midId, 'customerId'],
            [$midId, 'note'],
            [$midId, 'amount'],
            [$secretsId, 'customerId'],
            [$secretsId, 'midId'],
            [$secretsId, 'amount'],
            [$secretsId, 'secret'],
            [$secretsId, 'payload'],
            [$rightId, 'customerId'],
            [$rightId, 'tag'],
        ] as [$containerId, $key]) {
            $this->waitForJoinAttribute($databaseId, $containerId, $key);
        }

        $alice = $this->createJoinHardcoreRecord($databaseId, $customersId, [
            'name' => 'Alice',
            'code' => 'ALICE',
        ], $readAny);
        $bob = $this->createJoinHardcoreRecord($databaseId, $customersId, [
            'name' => 'Bob',
            'code' => 'BOB',
        ], $readAny);
        $carol = $this->createJoinHardcoreRecord($databaseId, $customersId, [
            'name' => 'Carol',
            'code' => 'CAROL',
        ], $readAny);
        $dave = $this->createJoinHardcoreRecord($databaseId, $customersId, [
            'name' => 'Dave',
            'code' => 'DAVE',
        ], $readAny);

        $aliceId = $alice['$id'];
        $bobId = $bob['$id'];
        $carolId = $carol['$id'];
        $daveId = $dave['$id'];

        $order200 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'customerId' => $aliceId,
            'partnerCode' => 'CAROL',
            'amount' => 200,
            'label' => 'visible-gamma',
        ], $readAny);
        $order313 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'customerId' => $aliceId,
            'partnerCode' => 'BOB',
            'amount' => 313,
            'label' => 'visible-alpha',
        ], $readAny);
        $order424 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'customerId' => $bobId,
            'partnerCode' => 'ALICE',
            'amount' => 424,
            'label' => 'visible-beta',
        ], $readAny);
        $order100 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'customerId' => $daveId,
            'partnerCode' => 'DAVE',
            'amount' => 100,
            'label' => 'visible-delta',
        ], $readAny);
        $order700 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'partnerCode' => 'ZZZ',
            'amount' => 700,
            'label' => 'visible-orphan',
        ], $readAny);
        $order8686 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'customerId' => $aliceId,
            'partnerCode' => 'ALICE',
            'amount' => 8686,
            'label' => 'combo-hard-alpha',
        ], $hidden);
        $order5151 = $this->createJoinHardcoreRecord($databaseId, $ordersId, [
            'partnerCode' => 'ZZZ',
            'amount' => 5151,
            'label' => 'combo-hard-alpha',
        ], $hidden);

        $midAlice = $this->createJoinHardcoreRecord($databaseId, $midId, [
            'customerId' => $aliceId,
            'note' => 'mid-visible',
            'amount' => 111,
        ], $midHidden);
        $this->createJoinHardcoreRecord($databaseId, $midId, [
            'customerId' => $bobId,
            'note' => 'mid-bob',
            'amount' => 122,
        ], $midHidden);
        $this->createJoinHardcoreRecord($databaseId, $midId, [
            'customerId' => $daveId,
            'note' => 'mid-dave',
            'amount' => 133,
        ], $midHidden);

        $this->createJoinHardcoreRecord($databaseId, $secretsId, [
            'customerId' => $aliceId,
            'midId' => $midAlice['$id'],
            'amount' => 8686,
            'secret' => 'combo-hard-alpha',
            'payload' => 5151,
        ], $hidden);

        $this->createJoinHardcoreRecord($databaseId, $rightId, [
            'customerId' => $aliceId,
            'tag' => 'right-ok',
        ], $readAny);
        $this->createJoinHardcoreRecord($databaseId, $rightId, [
            'customerId' => $bobId,
            'tag' => 'right-bob',
        ], $readAny);
        $this->createJoinHardcoreRecord($databaseId, $rightId, [
            'customerId' => $daveId,
            'tag' => 'right-dave',
        ], $readAny);

        self::$joinHardcoreCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'customersId' => $customersId,
            'ordersId' => $ordersId,
            'midId' => $midId,
            'secretsId' => $secretsId,
            'rightId' => $rightId,
            'aliceId' => $aliceId,
            'bobId' => $bobId,
            'carolId' => $carolId,
            'daveId' => $daveId,
            'customerIds' => [$aliceId, $bobId, $carolId, $daveId],
            'orderIds' => [
                $order100['$id'],
                $order200['$id'],
                $order313['$id'],
                $order424['$id'],
                $order700['$id'],
                $order8686['$id'],
                $order5151['$id'],
            ],
            'order100Id' => $order100['$id'],
            'order200Id' => $order200['$id'],
            'order313Id' => $order313['$id'],
            'order424Id' => $order424['$id'],
            'order700Id' => $order700['$id'],
            'order8686Id' => $order8686['$id'],
            'order5151Id' => $order5151['$id'],
            'order313CreatedAt' => $order313['$createdAt'] ?? '',
        ];

        return self::$joinHardcoreCache[$cacheKey];
    }

    /**
     * @param list<string> $permissions
     */
    protected function createJoinHardcoreContainer(string $databaseId, string $name, bool $documentSecurity, array $permissions): string
    {
        $result = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $this->joinServerHeaders(), [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => $name,
            $this->joinSecurityParam() => $documentSecurity,
            'permissions' => $permissions,
        ]);
        $this->assertSame(201, $result['headers']['status-code']);

        return $result['body']['$id'];
    }

    /**
     * @param array<string, mixed> $data
     * @param list<string> $permissions
     * @return array<string, mixed>
     */
    protected function createJoinHardcoreRecord(string $databaseId, string $containerId, array $data, array $permissions): array
    {
        $result = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $containerId), $this->joinServerHeaders(), [
            $this->joinRecordIdParam() => Id::unique(),
            'data' => $data,
            'permissions' => $permissions,
        ]);
        $this->assertSame(201, $result['headers']['status-code']);

        return $result['body'];
    }

    /**
     * @param list<string> $queries
     * @return array<string, mixed>
     */
    protected function joinHardcoreList(string $databaseId, string $containerId, array $queries): array
    {
        return $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($databaseId, $containerId, $queries));
    }

    /**
     * @param list<string> $queries
     * @return array<string, mixed>
     */
    protected function joinHardcoreGet(string $databaseId, string $containerId, string $recordId, array $queries): array
    {
        return $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($databaseId, $containerId, $recordId, $queries));
    }

    /**
     * @param array<string, mixed> $result
     * @return list<array<string, mixed>>
     */
    protected function joinHardcoreRows(array $result): array
    {
        return $this->joinListRecords($result);
    }

    protected function joinHardcoreTotal(array $result): int
    {
        return (int) ($result['body']['data'][$this->joinListField()]['total'] ?? 0);
    }

    protected function joinHardcoreField(array $row, string $suffix): mixed
    {
        $decoded = $this->decodeJoinData($row);
        if (\array_key_exists($suffix, $decoded)) {
            return $decoded[$suffix];
        }

        foreach ($decoded as $key => $value) {
            if (\is_string($key) && \str_ends_with($key, '.' . $suffix)) {
                return $value;
            }
        }

        if (\array_key_exists($suffix, $row)) {
            return $row[$suffix];
        }

        return null;
    }

    protected function joinHardcoreCursorId(array $row): string
    {
        $id = $row['_id'] ?? '';
        if (\is_string($id) && $id !== '') {
            return $id;
        }

        $decoded = $this->decodeJoinData($row);
        $decodedId = $decoded['$id'] ?? $decoded['_id'] ?? '';

        return \is_string($decodedId) ? $decodedId : '';
    }

    protected function encodedJsonContainsExactString(string $encoded, string $needle): bool
    {
        $decoded = \json_decode($encoded, true);
        if (!\is_array($decoded)) {
            return false;
        }

        return $this->jsonContainsExactString($decoded, $needle);
    }

    protected function jsonContainsExactString(mixed $value, string $needle): bool
    {
        if (\is_string($value)) {
            $decoded = \json_decode($value, true);
            if (\is_array($decoded)) {
                return $this->jsonContainsExactString($decoded, $needle);
            }

            return $value === $needle;
        }

        if (!\is_array($value)) {
            return false;
        }

        foreach ($value as $child) {
            if ($this->jsonContainsExactString($child, $needle)) {
                return true;
            }
        }

        return false;
    }

    /**
     * @param array<int, array<string, mixed>> $rows
     */
    protected function assertJoinHardcoreClientHidden(array $result, array $rows, array $amounts = []): void
    {
        $encoded = $this->joinEncodedBody($result);
        $this->assertStringNotContainsString('combo-hard-alpha', $encoded);
        $this->assertStringNotContainsString('user:combo-hard-hidden', $encoded);
        $this->assertSame(false, \in_array(8686, $amounts, true));
        $this->assertSame(false, \in_array(5151, $amounts, true));
        $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8686));
        $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 5151));
        $this->assertSame(false, $this->encodedJsonContainsExactString($encoded, '8686'));
        $this->assertSame(false, $this->encodedJsonContainsExactString($encoded, '5151'));

        foreach ($rows as $row) {
            $dataString = $row['data'] ?? '';
            if (\is_string($dataString) && $dataString !== '') {
                $this->assertStringNotContainsString('combo-hard-alpha', $dataString);
                $this->assertStringNotContainsString('user:combo-hard-hidden', $dataString);
                $this->assertSame(false, $this->encodedJsonContainsScalar($dataString, 8686));
                $this->assertSame(false, $this->encodedJsonContainsScalar($dataString, 5151));
                $this->assertSame(false, $this->encodedJsonContainsExactString($dataString, '8686'));
                $this->assertSame(false, $this->encodedJsonContainsExactString($dataString, '5151'));
            }

            $decoded = $this->decodeJoinData($row);
            $decodedEncoded = (string) \json_encode($decoded);
            $this->assertStringNotContainsString('combo-hard-alpha', $decodedEncoded);
            $this->assertStringNotContainsString('user:combo-hard-hidden', $decodedEncoded);
            $this->assertSame(false, \in_array('combo-hard-alpha', $decoded, true));
            $this->assertSame(false, \in_array(8686, $decoded, true));
            $this->assertSame(false, \in_array(5151, $decoded, true));
            $this->assertSame(false, \in_array('8686', $decoded, true));
            $this->assertSame(false, \in_array('5151', $decoded, true));
            $this->assertSame(false, $this->jsonContainsScalar($decoded, 8686));
            $this->assertSame(false, $this->jsonContainsScalar($decoded, 5151));
            $this->assertSame(false, $this->jsonContainsExactString($decoded, '8686'));
            $this->assertSame(false, $this->jsonContainsExactString($decoded, '5151'));
            $this->assertSame(false, $this->jsonContainsExactString($decoded, 'combo-hard-alpha'));

            $permissions = $row['_permissions'] ?? [];
            $permissionsEncoded = (string) \json_encode($permissions);
            $this->assertStringNotContainsString('combo-hard-alpha', $permissionsEncoded);
            $this->assertStringNotContainsString('user:combo-hard-hidden', $permissionsEncoded);

            $decodedPermissions = $decoded['sec.$permissions'] ?? $decoded['ord.$permissions'] ?? $decoded['$permissions'] ?? [];
            $decodedPermissionsEncoded = (string) \json_encode($decodedPermissions);
            $this->assertStringNotContainsString('user:combo-hard-hidden', $decodedPermissionsEncoded);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreSameTableTwoAliasesIndependentPredicates(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $listed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::join($data['ordersId'], 'alpha', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['ordersId'], 'beta', [Query::on('code', 'partnerCode')])->toString(),
            Query::select(['name', 'code', 'alpha.amount', 'beta.amount', 'alpha.label', 'beta.label'])->toString(),
        ]);

        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $listed['body']);
        $rows = $this->joinHardcoreRows($listed);
        $amounts = $this->joinComboAmounts($rows);

        $alicePairs = [];
        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $this->assertArrayHasKey('alpha.amount', $decoded);
            $this->assertArrayHasKey('beta.amount', $decoded);
            if (($decoded['name'] ?? null) === 'Alice') {
                $alicePairs[] = [(int) $decoded['alpha.amount'], (int) $decoded['beta.amount']];
            }
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            $this->assertNotSame($data['order5151Id'], $row['_id'] ?? null);
        }

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array([313, 424], $alicePairs, true));
            $this->assertSame(false, \in_array([313, 313], $alicePairs, true));
            $this->assertJoinHardcoreClientHidden($listed, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $independent = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::join($data['ordersId'], 'alpha', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['ordersId'], 'beta', [Query::on('code', 'partnerCode')])->toString(),
            Query::equal('alpha.amount', [313])->toString(),
            Query::equal('beta.amount', [424])->toString(),
            Query::select(['name', 'alpha.amount', 'beta.amount'])->toString(),
        ]);

        $this->assertSame(200, $independent['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $independent['body']);
        $independentRows = $this->joinHardcoreRows($independent);
        $independentAmounts = $this->joinComboAmounts($independentRows);

        if ($this->getSide() === 'client') {
            $this->assertGreaterThanOrEqual(1, \count($independentRows));
            foreach ($independentRows as $row) {
                $decoded = $this->decodeJoinData($row);
                $this->assertSame('Alice', $decoded['name'] ?? null);
                $this->assertSame($data['aliceId'], $row['_id'] ?? null);
                $this->assertSame(313, (int) $decoded['alpha.amount']);
                $this->assertSame(424, (int) $decoded['beta.amount']);
            }
            $this->assertJoinHardcoreClientHidden($independent, $independentRows, $independentAmounts);
        } else {
            $this->assertSame(true, \in_array(313, $independentAmounts, true));
        }

        $hiddenOnly = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::join($data['ordersId'], 'alpha', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['ordersId'], 'beta', [Query::on('code', 'partnerCode')])->toString(),
            Query::equal('alpha.amount', [8686])->toString(),
            Query::select(['name', 'alpha.amount', 'beta.amount'])->toString(),
        ]);

        $this->assertSame(200, $hiddenOnly['headers']['status-code']);
        $hiddenRows = $this->joinHardcoreRows($hiddenOnly);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey('errors', $hiddenOnly['body']);
            $this->assertSame(0, \count($hiddenRows));
            $this->assertSame(0, $this->joinHardcoreTotal($hiddenOnly));
            $this->assertJoinHardcoreClientHidden($hiddenOnly, $hiddenRows, $this->joinComboAmounts($hiddenRows));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreSelfJoinOnIdDoesNotSmashIdentity(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $queries = [
            Query::join($data['customersId'], 'peer', [Query::on('$id', '$id')])->toString(),
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'peer.name', 'peer.$id', 'ord.amount', 'ord.$id'])->toString(),
        ];

        $listed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], $queries);
        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $listed['body']);
        $rows = $this->joinHardcoreRows($listed);
        $this->assertNotEmpty($rows);
        $amounts = $this->joinComboAmounts($rows);

        foreach ($rows as $row) {
            $id = $row['_id'] ?? null;
            $decoded = $this->decodeJoinData($row);
            $this->assertSame(true, \in_array($id, $data['customerIds'], true));
            $this->assertSame(false, \in_array($id, $data['orderIds'], true));
            if (\array_key_exists('$id', $decoded)) {
                $this->assertSame($id, $decoded['$id']);
                $this->assertSame(true, \in_array($decoded['$id'], $data['customerIds'], true));
                $this->assertSame(false, \in_array($decoded['$id'], $data['orderIds'], true));
            }
            $peerId = $decoded['peer.$id'] ?? null;
            if (\is_string($peerId) && $peerId !== '') {
                $this->assertSame(true, \in_array($peerId, $data['customerIds'], true));
            }
        }

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($listed, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $got = $this->joinHardcoreGet($data['databaseId'], $data['customersId'], $data['aliceId'], [
            Query::join($data['customersId'], 'peer', [Query::on('$id', '$id')])->toString(),
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'peer.name', 'peer.$id', 'ord.amount'])->toString(),
        ]);

        $this->assertSame(200, $got['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $got['body']);
        $record = $this->joinGetRecord($got);
        $decoded = $this->decodeJoinData($record);
        $this->assertSame($data['aliceId'], $record['_id']);
        $this->assertSame('Alice', $decoded['name'] ?? null);
        $this->assertSame(false, \in_array($record['_id'] ?? null, $data['orderIds'], true));
        if (\array_key_exists('$id', $decoded)) {
            $this->assertSame($data['aliceId'], $decoded['$id']);
        }

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($got, [$record], $this->joinComboAmounts([$record]));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreLeftInnerRightMixedDocSec(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $result = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['midId'], 'mid', [Query::on('$id', 'customerId')])->toString(),
            Query::rightJoin($data['rightId'], 'rt', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.amount', 'mid.note', 'rt.tag'])->toString(),
        ]);

        $this->assertSame(200, $result['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinHardcoreRows($result);
        $this->assertNotEmpty($rows);
        $amounts = $this->joinComboAmounts($rows);
        $names = [];
        $notes = [];

        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $name = $decoded['name'] ?? null;
            if (\is_string($name) && $name !== '') {
                $names[] = $name;
            }
            $note = $decoded['mid.note'] ?? $decoded['note'] ?? null;
            if (\is_string($note) && $note !== '') {
                $notes[] = $note;
            }
            $this->assertNotSame('Carol', $name);
            $id = $row['_id'] ?? null;
            if (\is_string($id) && $id !== '') {
                $this->assertSame(true, \in_array($id, $data['customerIds'], true));
                $this->assertSame(false, \in_array($id, $data['orderIds'], true));
            }
        }

        $this->assertSame(false, \in_array('Carol', $names, true));
        $this->assertSame(true, \in_array('mid-visible', $notes, true));

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertJoinHardcoreClientHidden($result, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreChainAOnBOffCOnHidesC(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $result = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::join($data['midId'], 'mid', [Query::on('$id', 'customerId')])->toString(),
            Query::leftJoin($data['secretsId'], 'sec', [Query::on('mid.$id', 'midId')])->toString(),
            Query::select(['name', 'mid.note', 'mid.amount', 'sec.secret', 'sec.amount', 'sec.payload'])->toString(),
        ]);

        $this->assertSame(200, $result['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinHardcoreRows($result);
        $this->assertNotEmpty($rows);
        $amounts = $this->joinComboAmounts($rows);
        $notes = [];

        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $note = $decoded['mid.note'] ?? $decoded['note'] ?? null;
            if (\is_string($note) && $note !== '') {
                $notes[] = $note;
            }
            if (($decoded['name'] ?? null) === 'Alice') {
                $this->assertSame('mid-visible', $note);
                $midAmount = $decoded['mid.amount'] ?? $decoded['amount'] ?? null;
                $this->assertSame(111, (int) $midAmount);
            }

            $dataString = $row['data'] ?? '';
            $this->assertIsString($dataString);
            if ($this->getSide() === 'client') {
                $this->assertStringNotContainsString('combo-hard-alpha', $dataString);
                $this->assertSame(false, $this->encodedJsonContainsScalar($dataString, 8686));
                $this->assertSame(false, $this->encodedJsonContainsExactString($dataString, '8686'));
                $this->assertSame(false, $this->encodedJsonContainsExactString($dataString, 'combo-hard-alpha'));
            }
        }

        $this->assertSame(true, \in_array('mid-visible', $notes, true));

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($result, $rows, $amounts);
            foreach ($rows as $row) {
                $decoded = $this->decodeJoinData($row);
                $this->assertNotSame('combo-hard-alpha', $decoded['sec.secret'] ?? $decoded['secret'] ?? null);
            }
        } else {
            $this->assertSame(true, \in_array(111, $amounts, true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreFullOuterJoinSideCursorPageWalk(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $orderQueries = [
            Query::fullOuterJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::orderAsc('ord.amount')->toString(),
            Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
        ];

        $ordered = $this->joinHardcoreList($data['databaseId'], $data['customersId'], $orderQueries);
        $this->assertSame(200, $ordered['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $ordered['body']);
        $rows = $this->joinHardcoreRows($ordered);
        $this->assertNotEmpty($rows);
        $amounts = $this->joinComboAmounts($rows);

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertSame(true, \in_array(700, $amounts, true));
            $this->assertJoinHardcoreClientHidden($ordered, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $cursorRow = null;
        foreach ($rows as $row) {
            $amount = $this->joinHardcoreField($row, 'amount');
            $id = $this->joinHardcoreCursorId($row);
            if (\is_numeric($amount) && $id !== '') {
                $cursorRow = $row;
                break;
            }
        }

        $this->assertNotNull($cursorRow);
        $cursorId = $this->joinHardcoreCursorId($cursorRow);
        $this->assertNotSame('', $cursorId);
        $this->assertSame(true, \is_numeric($this->joinHardcoreField($cursorRow, 'amount')));
        $this->assertSame(false, \in_array($cursorId, [$data['order700Id'], $data['order5151Id'], $data['order8686Id']], true));

        $firstPage = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $firstPage['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $firstPage['body']);
        $firstRows = $this->joinHardcoreRows($firstPage);
        $this->assertSame(1, \count($firstRows));

        $after = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $after['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $after['body']);
        $afterRows = $this->joinHardcoreRows($after);
        $this->assertSame(1, \count($afterRows));
        $afterId = $afterRows[0]['_id'] ?? '';
        $this->assertNotSame('', $afterId);
        $this->assertNotSame($cursorId, $afterId);

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($after, $afterRows, $this->joinComboAmounts($afterRows));
        }

        $afterAmount = $this->joinHardcoreField($afterRows[0], 'amount');
        $cursorAmount = $this->joinHardcoreField($cursorRow, 'amount');
        if (\is_numeric($afterAmount) && \is_numeric($cursorAmount)) {
            $this->assertSame(true, (int) $afterAmount >= (int) $cursorAmount);
        }

        $before = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::cursorBefore(new Document(['$id' => $afterId]))->toString(),
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $before['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $before['body']);
        $beforeRows = $this->joinHardcoreRows($before);
        $this->assertLessThanOrEqual(1, \count($beforeRows));
        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($before, $beforeRows, $this->joinComboAmounts($beforeRows));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreAndOrMixMainAndJoinFilters(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $mixed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::leftJoin($data['secretsId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::and([
                Query::equal('name', ['Alice']),
                Query::or([
                    Query::equal('ord.amount', [313]),
                    Query::equal('sec.amount', [8686]),
                ]),
            ])->toString(),
            Query::select(['name', 'ord.amount', 'sec.amount', 'sec.secret'])->toString(),
        ]);

        $this->assertSame(200, $mixed['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $mixed['body']);
        $mixedRows = $this->joinHardcoreRows($mixed);
        $mixedAmounts = $this->joinComboAmounts($mixedRows);

        if ($this->getSide() === 'client') {
            $this->assertNotEmpty($mixedRows);
            foreach ($mixedRows as $row) {
                $decoded = $this->decodeJoinData($row);
                $this->assertSame('Alice', $decoded['name'] ?? null);
                $this->assertSame($data['aliceId'], $row['_id'] ?? null);
            }
            $this->assertSame(true, \in_array(313, $mixedAmounts, true));
            $this->assertJoinHardcoreClientHidden($mixed, $mixedRows, $mixedAmounts);
        } else {
            $this->assertSame(true, \in_array(313, $mixedAmounts, true));
        }

        $hiddenOnly = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::leftJoin($data['secretsId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::and([
                Query::or([
                    Query::equal('name', ['Alice']),
                    Query::equal('ord.amount', [313]),
                ]),
                Query::equal('sec.secret', ['combo-hard-alpha']),
            ])->toString(),
            Query::select(['name', 'ord.amount', 'sec.amount', 'sec.secret'])->toString(),
        ]);

        $this->assertSame(200, $hiddenOnly['headers']['status-code']);
        $hiddenRows = $this->joinHardcoreRows($hiddenOnly);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey('errors', $hiddenOnly['body']);
            $this->assertSame(0, \count($hiddenRows));
            $this->assertSame(0, $this->joinHardcoreTotal($hiddenOnly));
            $this->assertJoinHardcoreClientHidden($hiddenOnly, $hiddenRows, $this->joinComboAmounts($hiddenRows));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreMixedMainJoinOrderCursor(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $orderQueries = [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::orderAsc('name')->toString(),
            Query::orderDesc('ord.amount')->toString(),
            Query::select(['name', 'ord.amount'])->toString(),
        ];

        $ordered = $this->joinHardcoreList($data['databaseId'], $data['customersId'], $orderQueries);
        $this->assertSame(200, $ordered['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $ordered['body']);
        $rows = $this->joinHardcoreRows($ordered);
        $this->assertNotEmpty($rows);
        $amounts = $this->joinComboAmounts($rows);

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertJoinHardcoreClientHidden($ordered, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $first = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $first['body']);
        $firstRows = $this->joinHardcoreRows($first);
        $this->assertSame(1, \count($firstRows));
        $this->assertSame('Alice', $this->decodeJoinData($firstRows[0])['name'] ?? null);
        $cursorId = $this->joinHardcoreCursorId($firstRows[0]);
        $this->assertNotSame('', $cursorId);
        $this->assertSame($data['aliceId'], $cursorId);

        $after = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $after['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $after['body']);
        $afterRows = $this->joinHardcoreRows($after);
        $this->assertSame(1, \count($afterRows));
        $afterName = (string) ($this->decodeJoinData($afterRows[0])['name'] ?? '');
        $this->assertSame(true, $afterName >= 'Alice');
        $afterId = $afterRows[0]['_id'] ?? '';
        $this->assertNotSame('', $afterId);
        $this->assertNotSame($cursorId, $afterId);
        $this->assertSame(false, \in_array($afterId, $data['orderIds'], true));

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($after, $afterRows, $this->joinComboAmounts($afterRows));
        }

        $before = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::cursorBefore(new Document(['$id' => $afterId]))->toString(),
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $before['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $before['body']);
        $beforeRows = $this->joinHardcoreRows($before);
        $this->assertLessThanOrEqual(1, \count($beforeRows));
        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($before, $beforeRows, $this->joinComboAmounts($beforeRows));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreJoinSideOperatorsAndInternalAttrs(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $join = Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString();
        $select = Query::select(['name', 'ord.amount', 'ord.label', 'ord.$id', 'ord.$createdAt'])->toString();

        $contains = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            $join,
            Query::containsString('ord.label', ['visible'])->toString(),
            $select,
        ]);
        $this->assertSame(200, $contains['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $contains['body']);
        $containsRows = $this->joinHardcoreRows($contains);
        $this->assertNotEmpty($containsRows);
        $containsAmounts = $this->joinComboAmounts($containsRows);
        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $containsAmounts, true));
            $this->assertJoinHardcoreClientHidden($contains, $containsRows, $containsAmounts);
        } else {
            $this->assertSame(true, \in_array(313, $containsAmounts, true));
        }

        $between = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            $join,
            Query::between('ord.amount', 100, 500)->toString(),
            $select,
        ]);
        $this->assertSame(200, $between['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $between['body']);
        $betweenRows = $this->joinHardcoreRows($between);
        $this->assertNotEmpty($betweenRows);
        $betweenAmounts = $this->joinComboAmounts($betweenRows);
        foreach ($betweenAmounts as $amount) {
            $this->assertSame(true, $amount >= 100 && $amount <= 500);
        }
        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($between, $betweenRows, $betweenAmounts);
        } else {
            $this->assertSame(true, \in_array(313, $betweenAmounts, true));
        }

        $starts = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            $join,
            Query::startsWith('ord.label', 'visible')->toString(),
            $select,
        ]);
        $this->assertSame(200, $starts['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $starts['body']);
        $startsRows = $this->joinHardcoreRows($starts);
        $this->assertNotEmpty($startsRows);
        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($starts, $startsRows, $this->joinComboAmounts($startsRows));
        }

        $byId = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            $join,
            Query::equal('ord.$id', [$data['order313Id']])->toString(),
            $select,
        ]);
        $this->assertSame(200, $byId['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $byId['body']);
        $byIdRows = $this->joinHardcoreRows($byId);
        $this->assertNotEmpty($byIdRows);
        foreach ($byIdRows as $row) {
            $this->assertSame($data['aliceId'], $row['_id'] ?? null);
            $joinId = $this->decodeJoinData($row)['ord.$id'] ?? null;
            if (\is_string($joinId) && $joinId !== '') {
                $this->assertSame($data['order313Id'], $joinId);
            }
        }
        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($byId, $byIdRows, $this->joinComboAmounts($byIdRows));
        }

        $byCreated = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            $join,
            Query::between('ord.$createdAt', '1970-01-01', '2099-12-31')->toString(),
            $select,
        ]);
        $this->assertSame(200, $byCreated['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $byCreated['body']);
        $createdRows = $this->joinHardcoreRows($byCreated);
        $this->assertNotEmpty($createdRows);
        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($byCreated, $createdRows, $this->joinComboAmounts($createdRows));
        }

        $search = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            $join,
            Query::search('ord.label', 'visible')->toString(),
            $select,
        ]);
        if (!isset($search['body']['errors'])) {
            $searchRows = $this->joinHardcoreRows($search);
            if ($this->getSide() === 'client') {
                $this->assertJoinHardcoreClientHidden($search, $searchRows, $this->joinComboAmounts($searchRows));
            }
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreRightUnmatchedMainIdentityAndSelectSubset(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $result = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::rightJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
        ]);

        $this->assertSame(200, $result['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->joinHardcoreRows($result);
        $this->assertNotEmpty($rows);
        $encoded = $this->joinEncodedBody($result);
        $amounts = $this->joinComboAmounts($rows);
        $orphanSeen = false;

        foreach ($rows as $row) {
            $id = $row['_id'] ?? null;
            $decoded = $this->decodeJoinData($row);
            $name = $decoded['name'] ?? null;
            $this->assertSame(false, \in_array($id, $data['orderIds'], true));
            $this->assertArrayNotHasKey('ord.$id', $decoded);
            $this->assertArrayNotHasKey('ord.$permissions', $decoded);
            if (\is_string($row['data'] ?? null)) {
                $this->assertStringNotContainsString('ord.$id', $row['data']);
                $this->assertStringNotContainsString('ord.$permissions', $row['data']);
            }

            if ($name === null || $name === '') {
                $orphanSeen = true;
                $this->assertTrue($id === null || $id === '');
                $this->assertNotSame($data['order700Id'], $id);
                $amount = $this->joinHardcoreField($row, 'amount');
                if ($this->getSide() === 'client') {
                    $this->assertSame(700, (int) $amount);
                }
            } else {
                $this->assertSame(true, \in_array($id, $data['customerIds'], true));
            }
        }

        $this->assertSame(true, $orphanSeen);
        $this->assertSame(false, \str_contains($encoded, $data['order700Id']));

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertSame(true, \in_array(700, $amounts, true));
            $this->assertJoinHardcoreClientHidden($result, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreCoerceSecret8686IsRejectedAsInvalidQuery(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $result = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['secretsId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::equal('sec.amount', ['8686'])->toString(),
            Query::select(['name', 'sec.amount', 'sec.secret', 'sec.payload'])->toString(),
        ]);

        $this->assertSame(200, $result['headers']['status-code']);
        $rows = $this->joinHardcoreRows($result);
        $amounts = $this->joinComboAmounts($rows);
        $encoded = $this->joinEncodedBody($result);

        if ($this->getSide() === 'client') {
            $this->assertArrayHasKey('errors', $result['body']);
            $this->assertSame(0, \count($rows));
            $this->assertSame(0, $this->joinHardcoreTotal($result));
            $this->assertJoinHardcoreClientHidden($result, $rows, $amounts);
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 8686));
            $this->assertSame(false, $this->encodedJsonContainsExactString($encoded, '8686'));
            $this->assertSame(false, $this->encodedJsonContainsScalar($encoded, 5151));
            $this->assertSame(false, $this->encodedJsonContainsExactString($encoded, '5151'));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreSkipAuthMixedDocSecStillHidesSecrets(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $joinQueries = [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
        ];

        $control = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::select(['name'])->toString(),
        ]);
        $this->assertSame(200, $control['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $control['body']);
        $controlRows = $this->joinHardcoreRows($control);
        $this->assertNotEmpty($controlRows);
        $controlNames = [];
        foreach ($controlRows as $row) {
            $name = $this->decodeJoinData($row)['name'] ?? null;
            if (\is_string($name) && $name !== '') {
                $controlNames[] = $name;
            }
        }
        $this->assertSame(true, \in_array('Alice', $controlNames, true));

        $listed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], $joinQueries);
        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $listed['body']);
        $rows = $this->joinHardcoreRows($listed);
        $this->assertNotEmpty($rows);
        $this->assertSame(\count($rows), $this->graphqlTotal($listed));
        $amounts = $this->joinComboAmounts($rows);

        foreach ($rows as $row) {
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            $this->assertNotSame($data['order5151Id'], $row['_id'] ?? null);
        }

        if ($this->getSide() === 'client') {
            foreach ([200, 313, 424, 100] as $visible) {
                $this->assertSame(true, \in_array($visible, $amounts, true));
            }
            $this->assertJoinHardcoreClientHidden($listed, $rows, $amounts);
            $this->assertJoinHardcoreClientHidden($control, $controlRows, $this->joinComboAmounts($controlRows));
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $got = $this->joinHardcoreGet($data['databaseId'], $data['customersId'], $data['aliceId'], $joinQueries);
        $this->assertSame(200, $got['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $got['body']);
        $record = $this->joinGetRecord($got);
        $decoded = $this->decodeJoinData($record);
        $this->assertSame($data['aliceId'], $record['_id']);
        $this->assertSame('Alice', $decoded['name'] ?? null);
        $this->assertSame(false, \in_array($record['_id'] ?? null, $data['orderIds'], true));
        $this->assertNotSame($data['order8686Id'], $record['_id']);
        if (\array_key_exists('$id', $decoded)) {
            $this->assertSame($data['aliceId'], $decoded['$id']);
        }

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($got, [$record], $this->joinComboAmounts([$record]));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreNestedAndOrTwoAliasesIndependent(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $joins = [
            Query::join($data['ordersId'], 'alpha', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['ordersId'], 'beta', [Query::on('code', 'partnerCode')])->toString(),
        ];

        $listed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$joins,
            Query::and([
                Query::equal('alpha.amount', [313]),
                Query::or([
                    Query::equal('beta.amount', [424]),
                    Query::equal('alpha.amount', [8686]),
                ]),
            ])->toString(),
            Query::select(['name', 'alpha.amount', 'beta.amount'])->toString(),
        ]);

        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $listed['body']);
        $rows = $this->joinHardcoreRows($listed);
        $amounts = $this->joinComboAmounts($rows);
        $alicePairs = [];

        foreach ($rows as $row) {
            $decoded = $this->decodeJoinData($row);
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            $this->assertNotSame($data['order5151Id'], $row['_id'] ?? null);
            if (($decoded['name'] ?? null) === 'Alice') {
                $alicePairs[] = [(int) $decoded['alpha.amount'], (int) $decoded['beta.amount']];
            }
        }

        if ($this->getSide() === 'client') {
            $this->assertNotEmpty($rows);
            $this->assertSame(true, \in_array([313, 424], $alicePairs, true));
            foreach ($rows as $row) {
                $decoded = $this->decodeJoinData($row);
                $this->assertSame('Alice', $decoded['name'] ?? null);
                $this->assertSame($data['aliceId'], $row['_id'] ?? null);
                $this->assertSame(313, (int) $decoded['alpha.amount']);
                $this->assertSame(424, (int) $decoded['beta.amount']);
            }
            $this->assertJoinHardcoreClientHidden($listed, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $hiddenOnly = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$joins,
            Query::or([
                Query::equal('alpha.amount', [8686]),
                Query::equal('beta.label', ['combo-hard-alpha']),
            ])->toString(),
            Query::select(['name', 'alpha.amount', 'beta.amount', 'beta.label'])->toString(),
        ]);

        $this->assertSame(200, $hiddenOnly['headers']['status-code']);
        $hiddenRows = $this->joinHardcoreRows($hiddenOnly);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey('errors', $hiddenOnly['body']);
            $this->assertSame(0, \count($hiddenRows));
            $this->assertSame(0, $this->joinHardcoreTotal($hiddenOnly));
            $this->assertJoinHardcoreClientHidden($hiddenOnly, $hiddenRows, $this->joinComboAmounts($hiddenRows));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreLeftOnVsInnerWhereVsFojNull(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $left = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['secretsId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'sec.secret', 'sec.amount'])->toString(),
        ]);
        $this->assertSame(200, $left['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $left['body']);
        $leftRows = $this->joinHardcoreRows($left);
        $this->assertNotEmpty($leftRows);
        $leftAmounts = $this->joinComboAmounts($leftRows);
        $aliceSeen = false;

        foreach ($leftRows as $row) {
            $decoded = $this->decodeJoinData($row);
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            if (($decoded['name'] ?? null) === 'Alice') {
                $aliceSeen = true;
                $this->assertSame($data['aliceId'], $row['_id'] ?? null);
                $secret = $decoded['sec.secret'] ?? $decoded['secret'] ?? null;
                if ($this->getSide() === 'client') {
                    $this->assertSame(true, $secret === null || $secret === '');
                }
            }
        }

        $this->assertSame(true, $aliceSeen);

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($left, $leftRows, $leftAmounts);
        }

        $inner = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::join($data['secretsId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::equal('sec.amount', [8686])->toString(),
            Query::select(['name', 'sec.amount', 'sec.secret'])->toString(),
        ]);
        $this->assertSame(200, $inner['headers']['status-code']);
        $innerRows = $this->joinHardcoreRows($inner);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey('errors', $inner['body']);
            $this->assertSame(0, \count($innerRows));
            $this->assertSame(0, $this->joinHardcoreTotal($inner));
            $this->assertJoinHardcoreClientHidden($inner, $innerRows, $this->joinComboAmounts($innerRows));
        }

        $foj = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::fullOuterJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
        ]);
        $this->assertSame(200, $foj['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $foj['body']);
        $fojRows = $this->joinHardcoreRows($foj);
        $this->assertNotEmpty($fojRows);
        $fojAmounts = $this->joinComboAmounts($fojRows);

        foreach ($fojRows as $row) {
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            $this->assertNotSame($data['order5151Id'], $row['_id'] ?? null);
        }

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(700, $fojAmounts, true));
            $this->assertJoinHardcoreClientHidden($foj, $fojRows, $fojAmounts);
        } else {
            $this->assertSame(true, \in_array(313, $fojAmounts, true));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreFojPlusSecondAliasCursorRemap(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();
        $orderQueries = [
            Query::fullOuterJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::join($data['rightId'], 'rt', [Query::on('$id', 'customerId')])->toString(),
            Query::orderAsc('ord.amount')->toString(),
            Query::select(['name', 'ord.$id', 'ord.amount', 'rt.$id', 'rt.tag'])->toString(),
        ];

        $ordered = $this->joinHardcoreList($data['databaseId'], $data['customersId'], $orderQueries);
        $this->assertSame(200, $ordered['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $ordered['body']);
        $rows = $this->joinHardcoreRows($ordered);
        $this->assertNotEmpty($rows);
        $amounts = $this->joinComboAmounts($rows);

        $sortedAmounts = [];
        foreach ($rows as $row) {
            $id = $this->joinHardcoreCursorId($row);
            $this->assertNotSame($data['order8686Id'], $id);
            $this->assertNotSame($data['order5151Id'], $id);
            $amount = $this->joinHardcoreField($row, 'amount');
            if (\is_numeric($amount)) {
                if ($sortedAmounts !== []) {
                    $this->assertSame(true, (int) $amount >= $sortedAmounts[\count($sortedAmounts) - 1]);
                }
                $sortedAmounts[] = (int) $amount;
            }
        }

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($ordered, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true) || \in_array(200, $amounts, true));
        }

        $cursorIndex = null;
        $cursorRow = null;
        foreach ($rows as $index => $row) {
            $id = $this->joinHardcoreCursorId($row);
            $amount = $this->joinHardcoreField($row, 'amount');
            if ($id !== '' && \is_numeric($amount)) {
                $cursorIndex = $index;
                $cursorRow = $row;
                break;
            }
        }

        $this->assertNotNull($cursorRow);
        $cursorId = $this->joinHardcoreCursorId($cursorRow);
        $this->assertNotSame('', $cursorId);
        $this->assertSame(true, \is_numeric($this->joinHardcoreField($cursorRow, 'amount')));
        $this->assertNotSame($data['order8686Id'], $cursorId);
        $this->assertNotSame($data['order5151Id'], $cursorId);

        $after = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            ...$orderQueries,
            Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
            Query::limit(1)->toString(),
        ]);

        $this->assertSame(200, $after['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $after['body']);
        $afterRows = $this->joinHardcoreRows($after);
        $this->assertSame(1, \count($afterRows));
        $afterId = $this->joinHardcoreCursorId($afterRows[0]);
        if ($afterId !== '') {
            $this->assertNotSame($cursorId, $afterId);
        }
        $this->assertNotSame($data['order8686Id'], $afterId);
        $this->assertNotSame($data['order5151Id'], $afterId);

        $expectedAmount = null;
        foreach (\array_slice($rows, $cursorIndex + 1) as $row) {
            $amount = $this->joinHardcoreField($row, 'amount');
            if (\is_numeric($amount)) {
                $expectedAmount = (int) $amount;
                break;
            }
        }

        $afterAmount = $this->joinHardcoreField($afterRows[0], 'amount');
        if ($expectedAmount !== null && \is_numeric($afterAmount)) {
            $this->assertSame($expectedAmount, (int) $afterAmount);
        }

        if ($this->getSide() === 'client') {
            $this->assertJoinHardcoreClientHidden($after, $afterRows, $this->joinComboAmounts($afterRows));
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreGetDocumentSelectDottedJoinInternals(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $got = $this->joinHardcoreGet($data['databaseId'], $data['customersId'], $data['aliceId'], [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.amount', 'ord.$id', 'ord.$permissions'])->toString(),
        ]);

        $this->assertSame(200, $got['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $got['body']);
        $record = $this->joinGetRecord($got);
        $decoded = $this->decodeJoinData($record);
        $this->assertSame($data['aliceId'], $record['_id']);
        $this->assertSame('Alice', $decoded['name'] ?? null);
        $this->assertArrayHasKey('ord.$id', $decoded);
        $this->assertArrayHasKey('ord.$permissions', $decoded);

        $orderId = $decoded['ord.$id'];
        $this->assertContains($orderId, [$data['order200Id'], $data['order313Id'], $data['order8686Id']], 'the joined order is one of Alice\'s');
        $order = $this->joinHardcoreGet($data['databaseId'], $data['ordersId'], $orderId, []);
        $this->assertArrayNotHasKey('errors', $order['body'], 'the joined order is one the caller can read directly');
        $this->assertSame($this->joinGetRecord($order)['_permissions'] ?? null, $decoded['ord.$permissions'], 'a joined row exposes exactly the permissions a direct read of it exposes');

        if ($this->getSide() === 'client') {
            $this->assertContains($orderId, [$data['order200Id'], $data['order313Id']]);
            $this->assertJoinHardcoreClientHidden($got, [$record], $this->joinComboAmounts([$record]));
        }

        $listed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::join($data['midId'], 'mid', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'mid.$id', 'mid.note', 'mid.$permissions'])->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $listed['body']);
        $rows = \array_map($this->decodeJoinData(...), $this->joinHardcoreRows($listed));
        $this->assertCount(3, $rows, 'the collection has no document security, so every customer\'s row is joined whatever its document permissions');
        foreach ($rows as $row) {
            $this->assertSame([Permission::read(Role::user('jh-mid-hidden'))], $row['mid.$permissions'] ?? null);
            $mid = $this->joinHardcoreGet($data['databaseId'], $data['midId'], $row['mid.$id'], []);
            $this->assertArrayNotHasKey('errors', $mid['body']);
            $this->assertSame($this->joinGetRecord($mid)['_permissions'] ?? null, $row['mid.$permissions'], 'the join exposes no more than a direct read of the same row');
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreSelectedJoinSequencesBelongToReadableRows(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $joined = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.$id', 'ord.$sequence'])->toString(),
        ]);
        $direct = $this->client->call(Client::METHOD_GET, $this->joinRecordUrl($data['databaseId'], $data['ordersId']), \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::limit(100)->toString()],
        ]);

        $this->assertArrayNotHasKey('errors', $joined['body']);
        $this->assertSame(200, $direct['headers']['status-code']);
        $readable = [];
        foreach ($direct['body'][$this->joinItemsKey()] as $order) {
            $readable[$order['$id']] = (string) $order['$sequence'];
        }

        $joinedSequences = [];
        foreach ($this->joinHardcoreRows($joined) as $row) {
            $decoded = $this->decodeJoinData($row);
            $this->assertArrayNotHasKey('ord.$tenant', $decoded);
            $orderId = $decoded['ord.$id'] ?? null;
            if ($orderId === null || $orderId === '') {
                continue;
            }
            $this->assertArrayHasKey($orderId, $readable, 'every joined order is one the caller can list directly');
            $this->assertSame($readable[$orderId], (string) $decoded['ord.$sequence'], 'a joined sequence belongs to the joined row it came with');
            $joinedSequences[] = (string) $decoded['ord.$sequence'];
        }

        $this->assertNotEmpty($joinedSequences);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey($data['order8686Id'], $readable, 'the caller cannot list the hidden order, so no joined sequence can be its');
            $this->assertArrayNotHasKey($data['order5151Id'], $readable);
        } else {
            $this->assertArrayHasKey($data['order8686Id'], $readable);
            $this->assertContains($readable[$data['order8686Id']], $joinedSequences, 'a privileged caller joins the hidden order too');
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreCountSumFojExcludesSecret(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $listed = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::fullOuterJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
        ]);

        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $listed['body']);
        $rows = $this->joinHardcoreRows($listed);
        $this->assertNotEmpty($rows);
        $this->assertSame(\count($rows), $this->graphqlTotal($listed));
        $amounts = $this->joinComboAmounts($rows);

        foreach ($rows as $row) {
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            $this->assertNotSame($data['order5151Id'], $row['_id'] ?? null);
        }

        if ($this->getSide() === 'client') {
            $this->assertSame(true, \in_array(313, $amounts, true));
            $this->assertSame(true, \in_array(700, $amounts, true));
            $this->assertJoinHardcoreClientHidden($listed, $rows, $amounts);
        } else {
            $this->assertSame(true, \in_array(313, $amounts, true));
        }

        $hidden = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::fullOuterJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::equal('ord.amount', [8686])->toString(),
            Query::select(['name', 'ord.amount'])->toString(),
        ]);

        $this->assertSame(200, $hidden['headers']['status-code']);
        $hiddenRows = $this->joinHardcoreRows($hidden);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey('errors', $hidden['body']);
            $this->assertSame(0, \count($hiddenRows));
            $this->assertSame(0, $this->joinHardcoreTotal($hidden));
            $this->assertJoinHardcoreClientHidden($hidden, $hiddenRows, $this->joinComboAmounts($hiddenRows));
        }

        $customers = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [Query::limit(100)->toString()]);
        $orders = $this->joinHardcoreList($data['databaseId'], $data['ordersId'], [Query::limit(100)->toString()]);
        $this->assertArrayNotHasKey('errors', $customers['body']);
        $this->assertArrayNotHasKey('errors', $orders['body']);
        if ($this->getSide() === 'client') {
            $this->assertNotContains($data['order8686Id'], \array_column($this->joinHardcoreRows($orders), '_id'), 'Order 8686 is readable only by combo-hard-hidden');
            $this->assertNotContains($data['order5151Id'], \array_column($this->joinHardcoreRows($orders), '_id'), 'Order 5151 is readable only by combo-hard-hidden');
        }

        $pairs = Join::FullOuter->pairs(
            \array_map(
                fn (array $record): Customer => new Customer($record['_id'], $this->decodeJoinData($record)['name'], false),
                $this->joinHardcoreRows($customers),
            ),
            \array_map(
                function (array $record): Order {
                    $order = $this->decodeJoinData($record);

                    return new Order($record['_id'], $order['customerId'] ?? null, $order['amount'], $order['label'], 0, false);
                },
                $this->joinHardcoreRows($orders),
            ),
        );
        $expected = Summary::of($pairs);

        $aggregated = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::fullOuterJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::count('*', 'rowCount')->toString(),
            Query::count('ord.$id', 'orderCount')->toString(),
            Query::sum('ord.amount', 'amountSum')->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $aggregated['body']);
        $aggregates = $this->graphqlRows($aggregated);
        $this->assertCount(1, $aggregates);
        $this->assertSame($expected->rows, $this->aggregateInteger($aggregates[0], 'rowCount'));
        $this->assertSame($expected->orders, $this->aggregateInteger($aggregates[0], 'orderCount'));
        $this->assertSame($expected->sum, $this->aggregateInteger($aggregates[0], 'amountSum'));
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinHardcoreIsNotNullNotEqualSecretDoesNotLeak(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupJoinHardcoreFixture();

        $notNull = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['secretsId'], 'sec', [Query::on('$id', 'customerId')])->toString(),
            Query::isNotNull('sec.secret')->toString(),
            Query::select(['name', 'sec.secret', 'sec.amount', 'sec.payload'])->toString(),
        ]);
        $this->assertSame(200, $notNull['headers']['status-code']);
        $notNullRows = $this->joinHardcoreRows($notNull);

        if ($this->getSide() === 'client') {
            $this->assertArrayNotHasKey('errors', $notNull['body']);
            $this->assertSame(0, \count($notNullRows));
            $this->assertSame(0, $this->joinHardcoreTotal($notNull));
            $this->assertJoinHardcoreClientHidden($notNull, $notNullRows, $this->joinComboAmounts($notNullRows));
        }

        $notEqual = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
            Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
            Query::notEqual('ord.amount', 8686)->toString(),
            Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
        ]);
        $this->assertSame(200, $notEqual['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $notEqual['body']);
        $notEqualRows = $this->joinHardcoreRows($notEqual);
        $this->assertNotEmpty($notEqualRows);
        $notEqualAmounts = $this->joinComboAmounts($notEqualRows);

        foreach ($notEqualRows as $row) {
            $this->assertNotSame($data['order8686Id'], $row['_id'] ?? null);
            $this->assertNotSame($data['order5151Id'], $row['_id'] ?? null);
        }

        if ($this->getSide() === 'client') {
            foreach ([200, 313, 424, 100] as $visible) {
                $this->assertSame(true, \in_array($visible, $notEqualAmounts, true));
            }
            $this->assertJoinHardcoreClientHidden($notEqual, $notEqualRows, $notEqualAmounts);
        } else {
            $this->assertSame(true, \in_array(313, $notEqualAmounts, true));
        }

        $notContainsQuery = null;
        if (\method_exists(Query::class, 'notContainsString')) {
            $notContainsQuery = Query::notContainsString('ord.label', 'combo-hard-alpha')->toString();
        } elseif (\method_exists(Query::class, 'notContains')) {
            $notContainsQuery = Query::notContains('ord.label', ['combo-hard-alpha'])->toString();
        }

        if ($notContainsQuery !== null) {
            $notContains = $this->joinHardcoreList($data['databaseId'], $data['customersId'], [
                Query::leftJoin($data['ordersId'], 'ord', [Query::on('$id', 'customerId')])->toString(),
                $notContainsQuery,
                Query::select(['name', 'ord.amount', 'ord.label'])->toString(),
            ]);
            $this->assertSame(200, $notContains['headers']['status-code']);
            $notContainsRows = $this->joinHardcoreRows($notContains);

            if ($this->getSide() === 'client') {
                $this->assertArrayNotHasKey('errors', $notContains['body']);
                $this->assertJoinHardcoreClientHidden($notContains, $notContainsRows, $this->joinComboAmounts($notContainsRows));
            }
        }
    }

    /**
     * @var array<string, Fixture>
     */
    private static array $restrictedOrdersFixtures = [];

    /**
     * @var array<string, string>
     */
    private static array $aggregateDatabases = [];

    #[DataProvider('graphqlDatabaseApis')]
    public function testInnerJoinRowsTotalAndAggregatesMatchReadableRows(string $api): void
    {
        $this->graphqlApi = $api;

        $this->assertGraphQLJoinMatchesReadableRows(Join::Inner);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testLeftJoinRowsTotalAndAggregatesMatchReadableRows(string $api): void
    {
        $this->graphqlApi = $api;

        $this->assertGraphQLJoinMatchesReadableRows(Join::Left);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testRightJoinRowsTotalAndAggregatesMatchReadableRows(string $api): void
    {
        $this->graphqlApi = $api;

        $this->assertGraphQLJoinMatchesReadableRows(Join::Right);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testCrossJoinRowsTotalAndAggregatesMatchReadableRows(string $api): void
    {
        $this->graphqlApi = $api;

        $this->assertGraphQLJoinMatchesReadableRows(Join::Cross);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testFullOuterJoinRowsTotalAndAggregatesMatchReadableRows(string $api): void
    {
        $this->graphqlApi = $api;

        $this->assertGraphQLJoinMatchesReadableRows(Join::FullOuter);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinLimitAcceptsEightJoinsAndRejectsNine(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();
        $readable = \count($this->seedVisibleToCaller()->customers);

        $eight = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
            ...$this->selfJoins($fixture->customersId, 8),
            Query::select(['name'])->toString(),
            Query::limit(100)->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $eight['body'], 'Eight joins are within the limit');
        $this->assertCount($readable, $this->graphqlRows($eight));
        $this->assertSame($readable, $this->graphqlTotal($eight));

        $nine = [
            ...$this->selfJoins($fixture->customersId, 9),
            Query::select(['name'])->toString(),
        ];

        $this->assertRejectedLikeRest(
            $this->graphqlRecords($fixture->databaseId, $fixture->customersId, $nine),
            $this->restRecords($fixture->databaseId, $fixture->customersId, $nine),
            'A ninth join exceeds the limit',
        );
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testBareAggregateAttributeDeclaredByTwoJoinsRejected(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins() || !$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support join or aggregation queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();
        $seed = $this->seedVisibleToCaller();
        $orders = Query::join($fixture->ordersId, 'ord', [Query::on('$id', 'customerId')])->toString();
        $payments = Query::join($fixture->paymentsId, 'pay', [Query::on('ord.$id', 'orderId')])->toString();

        $qualified = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
            $orders,
            $payments,
            Query::count('*', 'rowCount')->toString(),
            Query::sum('ord.amount', 'orderTotal')->toString(),
            Query::sum('pay.amount', 'paymentTotal')->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $qualified['body']);
        $row = $this->graphqlRows($qualified)[0];
        $this->assertSame(\count($seed->joinedPayments()), $this->aggregateInteger($row, 'rowCount'));
        $this->assertSame($seed->joinedOrderTotal(), $this->aggregateInteger($row, 'orderTotal'));
        $this->assertSame($seed->joinedPaymentTotal(), $this->aggregateInteger($row, 'paymentTotal'));

        $ambiguous = [
            [Query::sum('amount', 'total')->toString()],
            [Query::count('*', 'rowCount')->toString(), Query::groupBy(['amount'])->toString()],
        ];

        foreach ($ambiguous as $queries) {
            $this->assertRejectedLikeRest(
                $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [$orders, $payments, ...$queries]),
                $this->restRecords($fixture->databaseId, $fixture->customersId, [$orders, $payments, ...$queries]),
                'Both joined collections declare amount',
            );
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testBareAggregateAttributeResolvesToTheOnlyJoinDeclaringIt(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins() || !$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support join or aggregation queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();
        $seed = $this->seedVisibleToCaller();
        $expected = Summary::of(Join::Inner->pairs($seed->customers, $seed->orders))->sum;
        $orders = Query::join($fixture->ordersId, 'ord', [Query::on('$id', 'customerId')])->toString();

        foreach (['amount', 'ord.amount'] as $attribute) {
            $summed = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
                $orders,
                Query::sum($attribute, 'total')->toString(),
            ]);

            $this->assertArrayNotHasKey('errors', $summed['body'], "sum('{$attribute}')");
            $this->assertSame($expected, $this->aggregateInteger($this->graphqlRows($summed)[0], 'total'), "sum('{$attribute}')");
        }

        $undeclared = [$orders, Query::sum('undeclared', 'total')->toString()];

        $this->assertRejectedLikeRest(
            $this->graphqlRecords($fixture->databaseId, $fixture->customersId, $undeclared),
            $this->restRecords($fixture->databaseId, $fixture->customersId, $undeclared),
            'No collection in the query declares the attribute',
        );
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinWithoutSelectReturnsMainAttributesAndAliasedJoinedAttributes(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();
        $seed = $this->seedVisibleToCaller();
        $join = Query::join($fixture->ordersId, 'ord', [Query::on('$id', 'customerId')])->toString();
        $joinedKeys = ['ord.$id', 'ord.customerId', 'ord.amount', 'ord.label', 'ord.flags', 'ord.scores'];
        $readableOrderIds = \array_map(static fn (Order $order): string => $order->id, $seed->orders);

        $direct = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [Query::limit(100)->toString()]);
        $this->assertArrayNotHasKey('errors', $direct['body']);
        $mainKeys = [];
        foreach ($this->joinListRecords($direct) as $record) {
            $mainKeys[$record['_id']] = \array_keys($this->decodeJoinData($record));
        }

        $listed = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [$join, Query::limit(100)->toString()]);
        $this->assertArrayNotHasKey('errors', $listed['body']);
        $records = $this->joinListRecords($listed);
        $this->assertCount(\count(Join::Inner->pairs($seed->customers, $seed->orders)), $records);

        foreach ($records as $record) {
            $data = $this->decodeJoinData($record);
            $this->assertArrayHasKey($record['_id'], $mainKeys);
            $this->assertSame($this->sortedStrings([...$mainKeys[$record['_id']], ...$joinedKeys]), $this->sortedStrings(\array_keys($data)));
            $this->assertSame($record['_id'], $data['ord.customerId']);
            $this->assertContains($data['ord.$id'], $readableOrderIds);
            $this->assertJoinedOrderValues($seed->order($data['ord.$id']), $data);
        }

        $got = $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($fixture->databaseId, $fixture->customersId, 'alice', [$join]));
        $this->assertArrayNotHasKey('errors', $got['body']);
        $data = $this->decodeJoinData($this->joinGetRecord($got));
        $this->assertSame($this->sortedStrings([...$mainKeys['alice'], ...$joinedKeys]), $this->sortedStrings(\array_keys($data)));
        $this->assertSame('alice', $data['ord.customerId']);
        $this->assertContains($data['ord.$id'], $readableOrderIds);
        $this->assertJoinedOrderValues($seed->order($data['ord.$id']), $data);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testBulkUpdateWithJoinQueryRejected(string $api): void
    {
        $this->graphqlApi = $api;

        $databaseId = $this->setupAggregateDatabase();
        $notesId = $this->createBulkNotes($databaseId);
        $peersId = $this->createSeedContainer($databaseId, 'bulkPeers' . Id::unique(), false, [
            Permission::read(Role::any()),
            Permission::create(Role::any()),
        ]);

        foreach ([$peersId, Database::METADATA] as $joined) {
            $queries = [Query::leftJoin($joined, 'peer', [Query::on('$id', '$id')])->toString()];

            $rest = $this->client->call(Client::METHOD_PATCH, $this->joinRecordUrl($databaseId, $notesId), $this->joinServerHeaders(), [
                'data' => ['note' => 'rewritten'],
                'queries' => $queries,
            ]);
            $graphql = $this->graphqlJoinWithKey($this->getQuery($this->isTablesDB() ? self::UPDATE_ROWS : self::UPDATE_DOCUMENTS), [
                'databaseId' => $databaseId,
                $this->joinContainerIdParam() => $notesId,
                'data' => ['note' => 'rewritten'],
                'queries' => $queries,
            ], $this->getProject()['apiKey']);

            $this->assertRejectedLikeRest($graphql, $rest, "A bulk update joining '{$joined}' must be rejected");
        }

        $this->assertBulkNotesUntouched($databaseId, $notesId);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testBulkDeleteWithJoinQueryRejected(string $api): void
    {
        $this->graphqlApi = $api;

        $databaseId = $this->setupAggregateDatabase();
        $notesId = $this->createBulkNotes($databaseId);
        $peersId = $this->createSeedContainer($databaseId, 'bulkPeers' . Id::unique(), false, [
            Permission::read(Role::any()),
            Permission::create(Role::any()),
        ]);

        foreach ([$peersId, Database::METADATA] as $joined) {
            $queries = [Query::leftJoin($joined, 'peer', [Query::on('$id', '$id')])->toString()];

            $rest = $this->client->call(Client::METHOD_DELETE, $this->joinRecordUrl($databaseId, $notesId), $this->joinServerHeaders(), [
                'queries' => $queries,
            ]);
            $graphql = $this->graphqlJoinWithKey($this->getQuery($this->isTablesDB() ? self::DELETE_ROWS : self::DELETE_DOCUMENTS), [
                'databaseId' => $databaseId,
                $this->joinContainerIdParam() => $notesId,
                'queries' => $queries,
            ], $this->getProject()['apiKey']);

            $this->assertRejectedLikeRest($graphql, $rest, "A bulk delete joining '{$joined}' must be rejected");
        }

        $this->assertBulkNotesUntouched($databaseId, $notesId);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testStatisticalAggregatesComputeOverReadableRowsOnly(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();
        $seed = $this->seedVisibleToCaller();

        $result = $this->graphqlRecords($fixture->databaseId, $fixture->ordersId, \array_map(
            static fn (Statistic $statistic): string => $statistic->query()->toString(),
            Statistic::cases(),
        ));

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->graphqlRows($result);
        $this->assertCount(1, $rows);

        foreach (Statistic::cases() as $statistic) {
            $this->assertStatistic($statistic->expected($seed), $statistic, $rows[0]);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testAggregatesOverAnEmptySetReturnZeroCountsAndNulls(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();

        $result = $this->graphqlRecords($fixture->databaseId, $fixture->ordersId, [
            Query::equal('label', ['nonexistent'])->toString(),
            ...\array_map(static fn (Statistic $statistic): string => $statistic->query()->toString(), Statistic::cases()),
        ]);

        $this->assertArrayNotHasKey('errors', $result['body']);
        $rows = $this->graphqlRows($result);
        $this->assertCount(1, $rows);

        foreach (Statistic::cases() as $statistic) {
            $this->assertStatistic($statistic->overEmptySet(), $statistic, $rows[0]);
        }
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testNumericAggregatesRejectStringAndArrayAttributes(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();

        foreach (['label', 'scores'] as $attribute) {
            foreach (Statistic::cases() as $statistic) {
                if (!$statistic->requiresNumber()) {
                    continue;
                }

                $queries = [$statistic->on($attribute)->toString()];
                $this->assertRejectedLikeRest(
                    $this->graphqlRecords($fixture->databaseId, $fixture->ordersId, $queries),
                    $this->restRecords($fixture->databaseId, $fixture->ordersId, $queries),
                    "{$statistic->method()->value}('{$attribute}')",
                );
            }
        }

        $labels = $this->seedVisibleToCaller()->labels();
        $accepted = $this->graphqlRecords($fixture->databaseId, $fixture->ordersId, [
            Query::count('label', 'labelTotal')->toString(),
            Query::min('label', 'firstLabel')->toString(),
            Query::max('label', 'lastLabel')->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $accepted['body']);
        $row = $this->graphqlRows($accepted)[0];
        $this->assertSame(\count($labels), $this->aggregateInteger($row, 'labelTotal'));
        $this->assertSame(\min($labels), $row['firstLabel'] ?? null);
        $this->assertSame(\max($labels), $row['lastLabel'] ?? null);
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testJoinQueriesRejectedWhereAdapterLacksJoins(string $api): void
    {
        $this->graphqlApi = $api;

        if ($this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter supports join queries');
        }

        $databaseId = $this->setupAggregateDatabase();
        $probesId = $this->createProbeContainer($databaseId);
        $peersId = $this->createSeedContainer($databaseId, 'probePeers' . Id::unique(), false, [
            Permission::read(Role::any()),
            Permission::create(Role::any()),
        ]);
        $queries = [Query::leftJoin($peersId, 'peer', [Query::on('$id', '$id')])->toString()];

        $plain = $this->graphqlRecords($databaseId, $probesId, []);
        $this->assertArrayNotHasKey('errors', $plain['body']);
        $this->assertSame(['probe'], \array_column($this->joinListRecords($plain), '_id'));

        $this->assertRejectedLikeRest(
            $this->graphqlRecords($databaseId, $probesId, $queries),
            $this->restRecords($databaseId, $probesId, $queries),
            'A join on an adapter without joins',
        );

        $this->assertRejectedLikeRest(
            $this->graphqlJoin($this->joinGetQuery(), $this->joinGetVariables($databaseId, $probesId, 'probe', $queries)),
            $this->client->call(Client::METHOD_GET, $this->joinRecordUrl($databaseId, $probesId, 'probe'), $this->restHeaders(), ['queries' => $queries]),
            'A join on a single record on an adapter without joins',
        );
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testAggregateQueriesRejectedWhereAdapterLacksAggregations(string $api): void
    {
        $this->graphqlApi = $api;

        if ($this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter supports aggregation queries');
        }

        $databaseId = $this->setupAggregateDatabase();
        $probesId = $this->createProbeContainer($databaseId);

        $plain = $this->graphqlRecords($databaseId, $probesId, []);
        $this->assertArrayNotHasKey('errors', $plain['body']);
        $this->assertSame(['probe'], \array_column($this->joinListRecords($plain), '_id'));

        $aggregations = [
            [Query::count('*', 'rowCount')->toString()],
            [Query::count('*', 'rowCount')->toString(), Query::groupBy(['$id'])->toString()],
        ];

        foreach ($aggregations as $queries) {
            $this->assertRejectedLikeRest(
                $this->graphqlRecords($databaseId, $probesId, $queries),
                $this->restRecords($databaseId, $probesId, $queries),
                'An aggregation on an adapter without aggregations',
            );
        }
    }

    protected function setupAggregateDatabase(): string
    {
        $cacheKey = ($this->getProject()['$id'] ?? 'default') . ':' . $this->graphqlApi;
        if (isset(self::$aggregateDatabases[$cacheKey])) {
            return self::$aggregateDatabases[$cacheKey];
        }

        $database = $this->client->call(Client::METHOD_POST, $this->joinApiBase(), $this->joinServerHeaders(), [
            'databaseId' => Id::unique(),
            'name' => 'aggregateGraphQL',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);

        return self::$aggregateDatabases[$cacheKey] = $database['body']['$id'];
    }

    protected function setupRestrictedOrdersFixture(): Fixture
    {
        $cacheKey = ($this->getProject()['$id'] ?? 'default') . ':' . $this->graphqlApi;
        if (isset(self::$restrictedOrdersFixtures[$cacheKey])) {
            return self::$restrictedOrdersFixtures[$cacheKey];
        }

        $databaseId = $this->setupAggregateDatabase();
        $suffix = Id::unique();
        $documentLevel = [Permission::create(Role::any())];

        $fixture = new Fixture(
            databaseId: $databaseId,
            customersId: $this->createSeedContainer($databaseId, 'roCustomers' . $suffix, true, $documentLevel),
            ordersId: $this->createSeedContainer($databaseId, 'roOrders' . $suffix, true, $documentLevel),
            paymentsId: $this->createSeedContainer($databaseId, 'roPayments' . $suffix, false, [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ]),
        );

        $attributes = [
            [$fixture->customersId, 'string', ['key' => 'name', 'size' => 64, 'required' => true]],
            [$fixture->ordersId, 'string', ['key' => 'customerId', 'size' => 36, 'required' => false]],
            [$fixture->ordersId, 'integer', ['key' => 'amount', 'required' => true]],
            [$fixture->ordersId, 'string', ['key' => 'label', 'size' => 32, 'required' => true]],
            [$fixture->ordersId, 'integer', ['key' => 'flags', 'required' => true]],
            [$fixture->ordersId, 'integer', ['key' => 'scores', 'required' => false, 'array' => true]],
            [$fixture->paymentsId, 'string', ['key' => 'orderId', 'size' => 36, 'required' => true]],
            [$fixture->paymentsId, 'integer', ['key' => 'amount', 'required' => true]],
        ];

        foreach ($attributes as [$containerId, $type, $payload]) {
            $created = $this->createJoinAttribute($databaseId, $containerId, $type, $payload);
            $this->assertSame(202, $created['headers']['status-code']);
        }

        foreach ($attributes as [$containerId, , $payload]) {
            $this->waitForJoinAttribute($databaseId, $containerId, $payload['key']);
        }

        $seed = Seed::create();

        foreach ($seed->customers as $customer) {
            $this->createSeedRecord($databaseId, $fixture->customersId, $customer->id, [
                'name' => $customer->name,
            ], $this->seedPermissions($customer->hidden));
        }

        foreach ($seed->orders as $order) {
            $this->createSeedRecord($databaseId, $fixture->ordersId, $order->id, [
                'customerId' => $order->customerId,
                'amount' => $order->amount,
                'label' => $order->label,
                'flags' => $order->flags,
                'scores' => [$order->flags, $order->amount],
            ], $this->seedPermissions($order->hidden));
        }

        foreach ($seed->payments as $payment) {
            $this->createSeedRecord($databaseId, $fixture->paymentsId, $payment->id, [
                'orderId' => $payment->orderId,
                'amount' => $payment->amount,
            ], $this->seedPermissions(false));
        }

        return self::$restrictedOrdersFixtures[$cacheKey] = $fixture;
    }

    #[DataProvider('graphqlDatabaseApis')]
    public function testDistinctRowsCarryNoStoredFields(string $api): void
    {
        $this->graphqlApi = $api;

        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support distinct queries');
        }

        $data = $this->setupJoinComboFixture();
        $field = $this->joinListField();
        $container = $this->joinContainerIdParam();
        $query = 'query listDistinct($databaseId: String!, $' . $container . ': String!, $queries: [String!]) {
            ' . $field . '(databaseId: $databaseId, ' . $container . ': $' . $container . ', queries: $queries) {
                ' . $this->joinItemsKey() . ' {
                    _id
                    _sequence
                    _createdAt
                    _updatedAt
                    _permissions
                    data
                }
            }
        }';

        $result = $this->graphqlJoin($query, $this->joinListVariables($data['databaseId'], $data['customersId'], [
            Query::distinct()->toString(),
            Query::select(['name'])->toString(),
        ]));

        $this->assertArrayNotHasKey('errors', $result['body'], \json_encode($result['body']) ?: '');
        $records = $this->joinListRecords($result);
        $this->assertCount(2, $records);
        $names = [];
        foreach ($records as $record) {
            foreach (['_id', '_sequence', '_createdAt', '_updatedAt', '_permissions'] as $stored) {
                $this->assertNull($record[$stored], "{$stored} of a distinct row");
            }
            $decoded = $this->decodeJoinData($record);
            $this->assertSame(['name'], \array_keys($decoded));
            $names[] = $decoded['name'];
        }
        \sort($names);
        $this->assertSame(['Alice', 'Carol'], $names);
    }

    protected function seedVisibleToCaller(): Seed
    {
        return Seed::create()->visibleTo($this->getSide() === 'client');
    }

    /**
     * @param list<string> $queries
     * @return array<string, mixed>
     */
    protected function graphqlRecords(string $databaseId, string $containerId, array $queries): array
    {
        return $this->graphqlJoin($this->joinListQuery(), $this->joinListVariables($databaseId, $containerId, $queries));
    }

    /**
     * @param array<string, mixed> $result
     * @return list<array<string, mixed>>
     */
    protected function graphqlRows(array $result): array
    {
        return \array_map(fn (array $record): array => $this->decodeJoinData($record), $this->joinListRecords($result));
    }

    /**
     * @param array<string, mixed> $result
     */
    protected function graphqlTotal(array $result): mixed
    {
        return $result['body']['data'][$this->joinListField()]['total'] ?? null;
    }

    /**
     * @param list<string> $queries
     * @return array<string, mixed>
     */
    protected function restRecords(string $databaseId, string $containerId, array $queries): array
    {
        return $this->client->call(Client::METHOD_GET, $this->joinRecordUrl($databaseId, $containerId), $this->restHeaders(), [
            'queries' => $queries,
        ]);
    }

    /**
     * GraphQL reports only the message of the REST error it wraps, so a rejection is pinned by the REST
     * response to the same request and a GraphQL error carrying exactly its message.
     *
     * @param array<string, mixed> $graphql
     * @param array<string, mixed> $rest
     */
    private function assertRejectedLikeRest(array $graphql, array $rest, string $message): void
    {
        $this->assertSame(400, $rest['headers']['status-code'], $message);
        $this->assertSame('general_query_invalid', $rest['body']['type'], $message);
        $this->assertArrayHasKey('errors', $graphql['body'], $message);
        $this->assertSame($rest['body']['message'], $graphql['body']['errors'][0]['message'] ?? null, $message);
    }

    private function assertGraphQLJoinMatchesReadableRows(Join $join): void
    {
        if (!$this->getSupportForJoins() || !$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support join or aggregation queries');
        }

        $fixture = $this->setupRestrictedOrdersFixture();
        $seed = $this->seedVisibleToCaller();
        $this->assertGraphQLDirectReadsMatchSeed($fixture, $seed);

        $pairs = $join->pairs($seed->customers, $seed->orders);
        $joinQuery = $join->query($fixture->ordersId, 'ord')->toString();

        $listed = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
            $joinQuery,
            Query::select(['name', 'ord.amount'])->toString(),
            Query::limit(100)->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $listed['body']);
        $this->assertPairRows($pairs, $this->graphqlRows($listed), "Rows of the {$join->name} join");
        $this->assertSame(\count($pairs), $this->graphqlTotal($listed), "Total of the {$join->name} join");

        $aggregated = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
            $joinQuery,
            Query::count('*', 'rowCount')->toString(),
            Query::count('ord.$id', 'orderCount')->toString(),
            Query::sum('ord.amount', 'amountSum')->toString(),
            Query::min('ord.amount', 'amountMinimum')->toString(),
            Query::max('ord.amount', 'amountMaximum')->toString(),
            Query::avg('ord.amount', 'amountAverage')->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $aggregated['body']);
        $rows = $this->graphqlRows($aggregated);
        $this->assertCount(1, $rows);
        $this->assertSummaryRow(Summary::of($pairs), $rows[0], "Aggregates of the {$join->name} join");

        $grouped = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
            $joinQuery,
            Query::groupBy(['ord.label'])->toString(),
            Query::count('*', 'rowCount')->toString(),
            Query::count('ord.$id', 'orderCount')->toString(),
            Query::sum('ord.amount', 'amountSum')->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $grouped['body']);
        $this->assertGroupRows($pairs, $this->graphqlRows($grouped), "Groups of the {$join->name} join");

        $filtered = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [
            $joinQuery,
            Query::groupBy(['ord.label'])->toString(),
            Query::sum('ord.amount', 'amountSum')->toString(),
            Query::having([Query::greaterThan('amountSum', Seed::GROUP_THRESHOLD)])->toString(),
        ]);

        $this->assertArrayNotHasKey('errors', $filtered['body']);
        $this->assertGroupLabels(Summary::labelsAbove($pairs, Seed::GROUP_THRESHOLD), $this->graphqlRows($filtered), "Groups of the {$join->name} join above the having threshold");
    }

    private function assertGraphQLDirectReadsMatchSeed(Fixture $fixture, Seed $seed): void
    {
        $customers = $this->graphqlRecords($fixture->databaseId, $fixture->customersId, [Query::limit(100)->toString()]);
        $this->assertArrayNotHasKey('errors', $customers['body']);
        $this->assertSame(
            $this->sortedStrings(\array_map(static fn (Customer $customer): string => $customer->id, $seed->customers)),
            $this->sortedStrings(\array_column($this->joinListRecords($customers), '_id')),
            'Customers a direct read returns',
        );

        $orders = $this->graphqlRecords($fixture->databaseId, $fixture->ordersId, [Query::limit(100)->toString()]);
        $this->assertArrayNotHasKey('errors', $orders['body']);
        $this->assertSame(
            $this->sortedStrings(\array_map(static fn (Order $order): string => $order->id, $seed->orders)),
            $this->sortedStrings(\array_column($this->joinListRecords($orders), '_id')),
            'Orders a direct read returns',
        );
    }

    /**
     * @return list<string>
     */
    private function selfJoins(string $collectionId, int $count): array
    {
        return \array_map(
            static fn (int $index): string => Query::join($collectionId, 'peer' . $index, [Query::on('$id', '$id')])->toString(),
            \range(1, $count),
        );
    }

    private function createBulkNotes(string $databaseId): string
    {
        $notesId = $this->createSeedContainer($databaseId, 'bulkNotes' . Id::unique(), false, [
            Permission::read(Role::any()),
            Permission::create(Role::any()),
            Permission::update(Role::any()),
            Permission::delete(Role::any()),
        ]);

        if ($this->getSupportForAttributes()) {
            $created = $this->createJoinAttribute($databaseId, $notesId, 'string', ['key' => 'note', 'size' => 32, 'required' => true]);
            $this->assertSame(202, $created['headers']['status-code']);
            $this->waitForJoinAttribute($databaseId, $notesId, 'note');
        }

        foreach (['n1', 'n2'] as $noteId) {
            $this->createSeedRecord($databaseId, $notesId, $noteId, ['note' => 'original'], [Permission::read(Role::any())]);
        }

        return $notesId;
    }

    private function assertBulkNotesUntouched(string $databaseId, string $notesId): void
    {
        $listed = $this->client->call(Client::METHOD_GET, $this->joinRecordUrl($databaseId, $notesId), $this->joinServerHeaders(), [
            'queries' => [Query::limit(100)->toString()],
        ]);

        $this->assertSame(200, $listed['headers']['status-code']);
        $notes = \array_column($listed['body'][$this->joinItemsKey()], 'note', '$id');
        \ksort($notes);
        $this->assertSame(['n1' => 'original', 'n2' => 'original'], $notes);
    }

    private function createProbeContainer(string $databaseId): string
    {
        $probesId = $this->createSeedContainer($databaseId, 'probes' . Id::unique(), false, [
            Permission::read(Role::any()),
            Permission::create(Role::any()),
        ]);
        $created = $this->createJoinAttribute($databaseId, $probesId, 'string', ['key' => 'name', 'size' => 32, 'required' => false]);
        $this->assertSame(202, $created['headers']['status-code']);
        $this->waitForJoinAttribute($databaseId, $probesId, 'name');
        $this->createSeedRecord($databaseId, $probesId, 'probe', ['name' => 'probe'], [Permission::read(Role::any())]);

        return $probesId;
    }

    /**
     * @param list<string> $permissions
     */
    private function createSeedContainer(string $databaseId, string $name, bool $documentSecurity, array $permissions): string
    {
        $created = $this->client->call(Client::METHOD_POST, $this->joinContainerUrl($databaseId), $this->joinServerHeaders(), [
            $this->joinContainerIdParam() => Id::unique(),
            'name' => $name,
            $this->joinSecurityParam() => $documentSecurity,
            'permissions' => $permissions,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);

        return $created['body']['$id'];
    }

    /**
     * @param array<string, mixed>|\stdClass $data
     * @param list<string> $permissions
     */
    private function createSeedRecord(string $databaseId, string $containerId, string $recordId, array|\stdClass $data, array $permissions): void
    {
        $created = $this->client->call(Client::METHOD_POST, $this->joinRecordUrl($databaseId, $containerId), $this->joinServerHeaders(), [
            $this->joinRecordIdParam() => $recordId,
            'data' => $data,
            'permissions' => $permissions,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
    }

    /**
     * @return list<string>
     */
    private function seedPermissions(bool $hidden): array
    {
        return $hidden
            ? [Permission::read(Role::user(Seed::HIDDEN_USER))]
            : [Permission::read(Role::any())];
    }

    /**
     * @return array<string, string>
     */
    private function restHeaders(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }
}
