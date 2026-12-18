<?php

use Appwrite\Encryption\Project\Owner;
use Utopia\Config\Config;
use Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Filter;
use Utopia\Database\Id;
use Utopia\Database\Index;
use Utopia\Query\OrderDirection;

$providers = Config::getParam('oAuthProviders', []);

$platformCollections = [
    'projects' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('projects'),
        'name' => 'Projects',
        'owner' => ['attribute' => '$sequence'],
        'attributes' => [
            Attribute::string(key: 'teamInternalId', required: true),
            Attribute::string(key: 'teamId'),
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'region', size: 128),
            Attribute::string(key: 'description', size: 256),
            Attribute::string(key: 'database', size: 256, required: true),
            Attribute::string(key: 'logo'),
            Attribute::string(key: 'url', size: 16384),
            Attribute::string(key: 'version', size: 16),
            Attribute::string(key: 'legalName', size: 256),
            Attribute::string(key: 'legalCountry', size: 256),
            Attribute::string(key: 'legalState', size: 256),
            Attribute::string(key: 'legalCity', size: 256),
            Attribute::string(key: 'legalAddress', size: 256),
            Attribute::string(key: 'legalTaxId', size: 256),
            Attribute::datetime(key: 'accessedAt'),
            Attribute::string(key: 'services', size: 16384, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'apis', size: 16384, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'smtp', size: 16384, default: [], filters: [Filter::Json, 'encrypt']),
            // TODO make sure size fits
            Attribute::string(key: 'templates', size: 1_000_000, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'auths', size: 16384, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'oAuthProviders', size: 16384, default: [], filters: [Filter::Json, 'encrypt']),
            Attribute::string(key: 'platforms', size: 16384, filters: ['subQueryPlatforms']),
            Attribute::string(key: 'webhooks', size: 16384, filters: ['subQueryWebhooks']),
            Attribute::string(key: 'keys', size: 16384, filters: ['subQueryKeys']),
            Attribute::string(key: 'search', size: 16384),
            Attribute::integer(key: 'pingCount', default: 0, signed: false),
            Attribute::datetime(key: 'pingedAt'),
            Attribute::string(key: 'labels', size: 128, default: [], array: true),
            Attribute::string(key: 'prefs', size: 65535, default: new \stdClass(), filters: [Filter::Json]),
            Attribute::string(key: 'onboarding', size: 65536, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'status', size: 100),
            // Version of the project key new values encrypt with, in projectKeys; 0 while the project has none
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
        ],
        'indexes' => [
            Index::fulltext(key: '_key_search', attributes: ['search']),
            Index::key(key: '_key_name', attributes: ['name'], lengths: [128], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_team', attributes: ['teamId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_pingCount', attributes: ['pingCount']),
            Index::key(key: '_key_pingedAt', attributes: ['pingedAt']),
            Index::key(key: '_key_database', attributes: ['database']),
            Index::key(key: '_key_region_accessed_at', attributes: ['region', 'accessedAt']),
            Index::key(key: '_key_accessedAt', attributes: ['accessedAt']),
            Index::key(key: '_key_teamInternalId', attributes: ['teamInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
        ],
    ],

    'projectKeys' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('projectKeys'),
        'name' => 'Project Keys',
        'attributes' => [
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'projectId'),
            Attribute::integer(key: 'version', required: true, signed: false),
            // Base64 of the key sealed by the wrapper, never the key itself
            Attribute::string(key: 'wrappedKey', size: 1024, required: true),
            // Wrapper that sealed the key, such as 'env'
            Attribute::string(key: 'wrapper', size: 32, required: true),
            // Master key version the wrapper sealed it with
            Attribute::string(key: 'wrapperVersion', size: 64, required: true),
            // Cipher the key encrypts data with
            Attribute::string(key: 'algorithm', size: 32, required: true),
            // 'active' (encrypts and decrypts) or 'decrypt-only'
            Attribute::string(key: 'status', size: 16, required: true),
            // When the version became decrypt-only
            Attribute::datetime(key: 'retiredAt'),
        ],
        'indexes' => [
            Index::unique(key: '_key_project_version', attributes: ['projectInternalId', 'version']),
        ],
    ],

    'schedules' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('schedules'),
        'name' => 'schedules',
        'owner' => [
            'by' => 'resourceType',
            'cases' => [
                SCHEDULE_RESOURCE_TYPE_FUNCTION => ['attribute' => 'projectInternalId'],
                SCHEDULE_RESOURCE_TYPE_EXECUTION => ['attribute' => 'projectInternalId'],
                SCHEDULE_RESOURCE_TYPE_MESSAGE => ['attribute' => 'projectInternalId'],
                // An organization's monitor may have no project; its schedules are the console's
                SCHEDULE_RESOURCE_TYPE_MONITOR => ['attribute' => 'projectInternalId', 'default' => ['project' => Owner::CONSOLE_PROJECT]],
                SCHEDULE_RESOURCE_TYPE_ESCALATION => ['attribute' => 'projectInternalId', 'default' => ['project' => Owner::CONSOLE_PROJECT]],
            ],
        ],
        'attributes' => [
            Attribute::string(key: 'resourceType', size: 100),
            Attribute::string(key: 'resourceInternalId'),
            Attribute::string(key: 'resourceId'),
            Attribute::datetime(key: 'resourceUpdatedAt'),
            Attribute::string(key: 'projectId'),
            Attribute::id(key: 'projectInternalId'),
            Attribute::string(key: 'schedule', size: 100),
            Attribute::integer(key: 'interval', signed: false, default: 0),
            Attribute::string(key: 'data', size: 65535, default: new \stdClass(), filters: [Filter::Json, 'encrypt']),
            Attribute::boolean(key: 'active'),
            Attribute::string(key: 'region', size: 10, required: true),
        ],
        'indexes' => [
            Index::key(key: '_key_region_resourceType_resourceUpdatedAt', attributes: ['region', 'resourceType', 'resourceUpdatedAt']),
            Index::key(key: '_key_region_resourceType_projectId_resourceId', attributes: ['region', 'resourceType', 'projectId', 'resourceId']),
            Index::key(key: '_key_region_resourceType_projectInternalId_resourceId', attributes: ['region', 'resourceType', 'projectInternalId', 'resourceId']),
            Index::key(key: '_key_project_id_region', attributes: ['projectId', 'region']),
            Index::key(key: '_key_project_internal_id_region', attributes: ['projectInternalId', 'region']),
            Index::key(key: '_key_region_rt_active', attributes: ['region', 'resourceType', 'active']),
        ],
    ],

    'platforms' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('platforms'),
        'name' => 'platforms',
        'attributes' => [
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'projectId'),
            Attribute::string(key: 'type'),
            Attribute::string(key: 'name', size: 256, required: true),
            // For app platforms
            Attribute::string(key: 'key'),
            // Unused at the moment
            Attribute::string(key: 'store', size: 256),
            // For web platforms
            Attribute::string(key: 'hostname', size: 256),
            // For Android platforms
            Attribute::string(key: 'fingerprints', size: 128, array: true),
        ],
        'indexes' => [
            Index::key(key: '_key_project', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_project_id', attributes: ['projectId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
        ],
    ],

    'keys' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('keys'),
        'name' => 'keys',
        'owner' => [
            // A project's key belongs to it; organization and account keys to the console
            'by' => 'resourceType',
            'cases' => [
                RESOURCE_TYPE_PROJECTS => ['attribute' => 'resourceInternalId'],
                RESOURCE_TYPE_TEAMS => ['project' => Owner::CONSOLE_PROJECT],
                RESOURCE_TYPE_USERS => ['project' => Owner::CONSOLE_PROJECT],
            ],
        ],
        'attributes' => [
            Attribute::string(key: 'resourceType'),
            Attribute::string(key: 'resourceId'),
            Attribute::string(key: 'resourceInternalId'),
            Attribute::string(key: 'name', required: true),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::string(key: 'scopes', required: true, array: true),
            // var_dump of \bin2hex(\random_bytes(128)) => string(256) doubling for encryption
            Attribute::string(key: 'secret', size: 512, required: true, filters: ['encrypt']),
            Attribute::datetime(key: 'expire'),
            Attribute::datetime(key: 'accessedAt'),
            Attribute::string(key: 'sdks', required: true, array: true),
        ],
        'indexes' => [
            Index::key(key: '_key_resource', attributes: ['resourceType', 'resourceInternalId']),
            Index::key(key: '_key_accessedAt', attributes: ['accessedAt']),
        ],
    ],

    'transfers' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('transfers'),
        'name' => 'transfers',
        'owner' => [
            // Only a project's transfers are stored here
            'by' => 'resourceType',
            'cases' => [
                RESOURCE_TYPE_PROJECTS => ['attribute' => 'resourceInternalId'],
            ],
        ],
        'attributes' => [
            // What is being transferred
            Attribute::string(key: 'resourceType', required: true),
            Attribute::string(key: 'resourceId', required: true),
            Attribute::string(key: 'resourceInternalId', required: true),
            // Who owns the resource when the transfer is created
            Attribute::string(key: 'senderType', required: true),
            Attribute::string(key: 'senderId', required: true),
            Attribute::string(key: 'senderInternalId', required: true),
            // Who may claim the resource; an empty recipientId allows any recipient of the type
            Attribute::string(key: 'recipientType', required: true),
            Attribute::string(key: 'recipientId', default: ''),
            Attribute::string(key: 'recipientInternalId', default: ''),
            // Encrypted rather than hashed, so the sender can copy the link again
            Attribute::string(key: 'secret', size: 512, required: true, filters: ['encrypt']),
            Attribute::datetime(key: 'expire', required: true),
        ],
        'indexes' => [
            Index::key(key: '_key_resource', attributes: ['resourceType', 'resourceInternalId']),
            Index::key(key: '_key_sender', attributes: ['senderType', 'senderInternalId']),
            Index::key(key: '_key_expire', attributes: ['expire']),
        ],
    ],

    'webhooks' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('webhooks'),
        'name' => 'webhooks',
        'owner' => ['attribute' => 'projectInternalId'],
        'attributes' => [
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'projectId'),
            Attribute::string(key: 'name', required: true),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::string(key: 'url', required: true),
            Attribute::string(key: 'httpUser'),
            Attribute::text(key: 'httpPass', size: 65535, filters: ['encrypt']),
            Attribute::boolean(key: 'security', required: true),
            Attribute::string(key: 'events', required: true, array: true),
            Attribute::string(key: 'signatureKey', size: 2048),
            Attribute::boolean(key: 'enabled', default: true),
            Attribute::string(key: 'logs', size: 1000000, default: ''),
            Attribute::integer(key: 'attempts', default: 0),
        ],
        'indexes' => [
            Index::key(key: '_key_project', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_project_id', attributes: ['projectId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
        ],
    ],

    'monitors' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('monitors'),
        'name' => 'Monitors',
        'attributes' => [
            Attribute::string(key: 'name', size: 128, required: true, default: ''),
            Attribute::string(key: 'monitorId', default: ''),
            Attribute::string(key: 'teamId', required: true, default: ''),
            Attribute::id(key: 'teamInternalId', required: true, default: ''),
            Attribute::string(key: 'projectId', default: ''),
            Attribute::id(key: 'projectInternalId'),
            Attribute::string(key: 'region', size: 16, default: ''),
            Attribute::string(key: 'type', size: 32, required: true, default: ''),
            Attribute::string(key: 'resourceType', size: 32, required: true, default: ''),
            Attribute::string(key: 'resourceId', required: true, default: ''),
            Attribute::id(key: 'resourceInternalId', required: true, default: ''),
            Attribute::string(key: 'rules', size: 1024, default: [], array: true),
            Attribute::string(key: 'metric', size: 64, required: true, default: ''),
            Attribute::string(key: 'comparator', size: 32, required: true, default: ''),
            Attribute::double(key: 'threshold', required: true, default: 0.0),
            Attribute::integer(key: 'window', required: true, default: 3600, signed: false),
            Attribute::integer(key: 'cooldown', required: true, default: 3600, signed: false),
            Attribute::string(key: 'notify', size: 32, default: ['owner'], array: true),
            Attribute::string(key: 'escalationId', default: ''),
            Attribute::string(key: 'severity', size: 16, default: 'warning'),
            Attribute::boolean(key: 'enabled', required: true, default: true),
            Attribute::string(key: 'status', size: 16, required: true, default: 'ok'),
            Attribute::double(key: 'value'),
            Attribute::datetime(key: 'evaluatedAt'),
            Attribute::datetime(key: 'triggeredAt'),
            Attribute::boolean(key: 'announced', default: false),
            Attribute::string(key: 'alertId', default: ''),
            Attribute::string(key: 'search', size: 2048),
        ],
        'indexes' => [
            Index::key(key: '_key_teamInternalId', attributes: ['teamInternalId']),
            Index::key(key: '_key_projectInternalId', attributes: ['projectInternalId']),
            Index::key(key: '_key_monitorId_project', attributes: ['monitorId', 'projectInternalId']),
            Index::key(key: '_key_resource', attributes: ['resourceType', 'resourceInternalId']),
            Index::key(key: '_key_region_enabled', attributes: ['region', 'enabled']),
            Index::key(key: '_key_escalationId', attributes: ['escalationId']),
            Index::fulltext(key: '_fulltext_search', attributes: ['search']),
        ],
    ],

    'monitorAlerts' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('monitorAlerts'),
        'name' => 'Monitor Alerts',
        'attributes' => [
            Attribute::string(key: 'name', size: 128, required: true, default: ''),
            Attribute::string(key: 'monitorId', required: true, default: ''),
            Attribute::id(key: 'monitorInternalId', required: true, default: ''),
            Attribute::string(key: 'teamId', required: true, default: ''),
            Attribute::id(key: 'teamInternalId', required: true, default: ''),
            Attribute::string(key: 'projectId', default: ''),
            Attribute::id(key: 'projectInternalId'),
            Attribute::string(key: 'region', size: 16, default: ''),
            Attribute::string(key: 'status', size: 16, required: true, default: 'firing'),
            Attribute::string(key: 'rules', size: 1024, default: [], array: true),
            Attribute::string(key: 'severity', size: 16, default: 'warning'),
            Attribute::string(key: 'type', size: 32, required: true, default: ''),
            Attribute::string(key: 'resourceType', size: 32, required: true, default: ''),
            Attribute::string(key: 'resourceId', required: true, default: ''),
            Attribute::string(key: 'metric', size: 64, required: true, default: ''),
            Attribute::string(key: 'comparator', size: 32, required: true, default: ''),
            Attribute::double(key: 'threshold', required: true, default: 0.0),
            Attribute::double(key: 'value', required: true, default: 0.0),
            Attribute::double(key: 'peak', required: true, default: 0.0),
            Attribute::integer(key: 'notifications', required: true, default: 0, signed: false),
            Attribute::datetime(key: 'resolvedAt'),
            Attribute::datetime(key: 'acknowledgedAt'),
            Attribute::string(key: 'acknowledgedBy', default: ''),
            Attribute::string(key: 'acknowledgedByName', size: 128, default: ''),
            Attribute::string(key: 'escalationId', default: ''),
            Attribute::string(key: 'escalationSteps', size: 65535, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'escalationUserIds', size: 1_000_000, default: [], filters: [Filter::Json]),
            Attribute::integer(key: 'escalationRepeat', default: 0, signed: false),
            Attribute::integer(key: 'escalationStep', default: 0, signed: false),
            Attribute::integer(key: 'escalationRound', default: 0, signed: false),
            Attribute::datetime(key: 'escalatesAt'),
            Attribute::string(key: 'search', size: 2048),
        ],
        'indexes' => [
            Index::key(key: '_key_teamInternalId', attributes: ['teamInternalId']),
            Index::key(key: '_key_project_status', attributes: ['projectInternalId', 'status']),
            Index::key(key: '_key_monitor_status', attributes: ['monitorInternalId', 'status']),
            Index::key(key: '_key_resource', attributes: ['resourceType', 'resourceId']),
            Index::key(key: '_key_region_status_resolvedAt', attributes: ['region', 'status', 'resolvedAt']),
            Index::fulltext(key: '_fulltext_search', attributes: ['search']),
        ],
    ],

    'escalations' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('escalations'),
        'name' => 'Escalations',
        'attributes' => [
            Attribute::string(key: 'name', size: 128, required: true, default: ''),
            // The ID the escalation was created with; `$id` is scoped to the organization (Escalations::id())
            Attribute::string(key: 'escalationId', default: ''),
            Attribute::string(key: 'teamId', required: true, default: ''),
            Attribute::id(key: 'teamInternalId', required: true, default: ''),
            Attribute::string(key: 'steps', size: 65535, default: [], filters: [Filter::Json]),
            Attribute::integer(key: 'repeat', default: 0, signed: false),
            Attribute::string(key: 'search', size: 2048),
        ],
        'indexes' => [
            Index::key(key: '_key_teamInternalId', attributes: ['teamInternalId']),
            Index::key(key: '_key_escalationId_team', attributes: ['escalationId', 'teamInternalId']),
            Index::fulltext(key: '_fulltext_search', attributes: ['search']),
        ],
    ],

    'notifications' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('notifications'),
        'name' => 'Notifications',
        'attributes' => [
            Attribute::string(key: 'messageId'),
            Attribute::string(key: 'recipientHash', size: 64, required: true),
            Attribute::string(key: 'type', size: 100, default: 'info'),
            Attribute::string(key: 'channel', size: 64, required: true),
            Attribute::string(key: 'resourceType', size: 64, required: true),
            Attribute::string(key: 'resourceId', required: true),
            Attribute::string(key: 'projectId', required: true),
            Attribute::id(key: 'projectInternalId', required: true),
            Attribute::string(key: 'teamId'),
            Attribute::id(key: 'teamInternalId'),
            Attribute::id(key: 'resourceInternalId', required: true),
            Attribute::string(key: 'parentResourceType', size: 64, required: true),
            Attribute::string(key: 'parentResourceId', required: true),
            Attribute::id(key: 'parentResourceInternalId', required: true),
            Attribute::string(key: 'title', size: 256, required: true),
            Attribute::string(key: 'body', size: 65535, required: true),
            Attribute::boolean(key: 'read', default: false),
            Attribute::datetime(key: 'firstSeen'),
            Attribute::datetime(key: 'lastSeen'),
            // What a console notification is about, such as an alert, and where it stands; empty for a notification about nothing that changes
            Attribute::string(key: 'subjectType', size: 64, default: ''),
            Attribute::string(key: 'subjectId', default: ''),
            Attribute::string(key: 'status', size: 16, default: ''),
        ],
        'indexes' => [
            Index::key(key: '_key_messageId', attributes: ['messageId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::unique(key: '_key_recipient', attributes: ['messageId', 'channel', 'recipientHash'], lengths: [Database::LENGTH_KEY, 64, 64], orders: [OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc]),
            Index::key(key: '_key_project', attributes: ['projectId', 'projectInternalId'], lengths: [Database::LENGTH_KEY, 0], orders: [OrderDirection::Asc, OrderDirection::Asc]),
            Index::key(key: '_key_team', attributes: ['teamId', 'teamInternalId']),
            Index::key(key: '_key_subject', attributes: ['subjectType', 'subjectId'], lengths: [64, Database::LENGTH_KEY], orders: [OrderDirection::Asc, OrderDirection::Asc]),
            Index::key(key: '_key_project_resource', attributes: ['projectId', 'projectInternalId', 'resourceType', 'resourceId', 'resourceInternalId'], lengths: [Database::LENGTH_KEY, 0, 64, Database::LENGTH_KEY, 0], orders: [OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc]),
            Index::key(key: '_key_project_parent_resource', attributes: ['projectId', 'projectInternalId', 'parentResourceType', 'parentResourceId', 'parentResourceInternalId'], lengths: [Database::LENGTH_KEY, 0, 64, Database::LENGTH_KEY, 0], orders: [OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc]),
        ],
    ],

    'certificates' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('certificates'),
        'name' => 'Certificates',
        'attributes' => [
            // The maximum total length of a domain name or number is 255 characters.
            // https://datatracker.ietf.org/doc/html/rfc2821#section-4.5.3.1
            // https://datatracker.ietf.org/doc/html/rfc5321#section-4.5.3.1.2
            Attribute::string(key: 'domain'),
            Attribute::datetime(key: 'issueDate'),
            Attribute::datetime(key: 'renewDate'),
            Attribute::integer(key: 'attempts'),
            Attribute::string(key: 'logs', size: 1000000),
            Attribute::datetime(key: 'updated'),
            Attribute::datetime(key: 'expireDate'),
            // Last state the certificate provider reported, or failed once generation gave up; a Utopia\Cdn\Certificates\Status value
            Attribute::string(key: 'status', size: 16, default: ''),
        ],
        'indexes' => [
            Index::key(key: '_key_domain', attributes: ['domain'], lengths: [255], orders: [OrderDirection::Asc]),
        ],
    ],

    'realtime' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('realtime'),
        'name' => 'Realtime Connections',
        'attributes' => [
            Attribute::string(key: 'container', required: true),
            Attribute::datetime(key: 'timestamp'),
            Attribute::string(key: 'value', size: 16384, required: true),
        ],
        'indexes' => [
            Index::key(key: '_key_timestamp', attributes: ['timestamp'], orders: [OrderDirection::Desc]),
        ]
    ],

    'rules' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('rules'),
        'name' => 'Rules',
        'attributes' => [
            Attribute::string(key: 'projectId', required: true),
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'domain', required: true),
            // 'api', 'redirect', 'deployment' (site or function)
            Attribute::string(key: 'type', size: 32),
            // 'manual', 'deployment', '' (empty)
            Attribute::string(key: 'trigger', size: 32, default: ''),
            Attribute::string(key: 'redirectUrl', size: 2048, default: ''),
            Attribute::integer(key: 'redirectStatusCode'),
            Attribute::string(key: 'deploymentResourceType', size: 32, default: ''),
            Attribute::string(key: 'deploymentId', default: ''),
            Attribute::string(key: 'deploymentInternalId', default: ''),
            Attribute::string(key: 'deploymentResourceId', default: ''),
            Attribute::string(key: 'deploymentResourceInternalId', default: ''),
            Attribute::string(key: 'deploymentVcsProviderBranch', default: ''),
            Attribute::string(key: 'status'),
            Attribute::string(key: 'certificateId'),
            Attribute::string(key: 'search', size: 16384),
            // "Appwrite" or empty string
            Attribute::string(key: 'owner', size: 16, default: ''),
            Attribute::string(key: 'region', size: 16, required: true),
            Attribute::string(key: 'logs', size: 1000000, default: ''),
            // Latest DNS record checks from verification, one ruleRecords row per record type
            Attribute::string(key: 'records', size: 16384, filters: ['subQueryRuleRecords']),
        ],
        'indexes' => [
            Index::fulltext(key: '_key_search', attributes: ['search']),
            Index::unique(key: '_key_domain', attributes: ['domain'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectInternalId', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectId', attributes: ['projectId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_type', attributes: ['type'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_trigger', attributes: ['trigger'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentResourceType', attributes: ['deploymentResourceType'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentResourceId', attributes: ['deploymentResourceId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentResourceInternalId', attributes: ['deploymentResourceInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentId', attributes: ['deploymentId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentInternalId', attributes: ['deploymentInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentVcsProviderBranch', attributes: ['deploymentVcsProviderBranch'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_owner', attributes: ['owner'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_piid_diid_drt', attributes: ['projectInternalId', 'deploymentInternalId', 'deploymentResourceType']),
            Index::key(key: '_key_region_status_createdAt', attributes: ['region', 'status', '$createdAt']),
        ],
    ],

    'ruleRecords' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('ruleRecords'),
        'name' => 'Rule Records',
        'attributes' => [
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'ruleInternalId', required: true),
            Attribute::string(key: 'ruleId'),
            // 'CAA', 'CNAME', 'A' or 'AAAA'
            Attribute::string(key: 'type', size: 16, required: true),
            // Hostname the record was looked up for, or the parent a blocking CAA record was found on
            Attribute::string(key: 'name', required: true),
            // Value the user must set
            Attribute::string(key: 'expected', required: true),
            // Values DNS returned, at most 10
            Attribute::string(key: 'current', array: true, default: []),
            // What each region saw, when the record was checked from several: id, name, status and values
            Attribute::string(key: 'regions', size: 65535, default: [], filters: [Filter::Json]),
            // 'verified', 'missing', 'mismatch', 'misplaced' or 'failed'
            Attribute::string(key: 'status', size: 16, required: true),
            Attribute::string(key: 'message', size: 1000, default: ''),
            Attribute::boolean(key: 'required', default: false),
        ],
        'indexes' => [
            Index::key(key: '_key_rule', attributes: ['ruleInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_project', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
        ],
    ],

    'installations' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('installations'),
        'name' => 'installations',
        'owner' => ['attribute' => 'projectInternalId'],
        'attributes' => [
            Attribute::string(key: 'projectId', required: true),
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'providerInstallationId', required: true),
            Attribute::string(key: 'organization', required: true),
            Attribute::string(key: 'provider', required: true),
            Attribute::boolean(key: 'personal', default: false),
            Attribute::text(key: 'personalAccessToken', size: 65535, filters: ['encrypt']),
            Attribute::datetime(key: 'personalAccessTokenExpiry'),
            Attribute::text(key: 'personalRefreshToken', size: 65535, filters: ['encrypt']),
            // Code review only: whether repositories added to the installation later are reviewed.
            Attribute::boolean(key: 'reviewNewRepositories', default: false),
        ],
        'indexes' => [
            Index::key(key: '_key_projectInternalId', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectId', attributes: ['projectId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerInstallationId', attributes: ['providerInstallationId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
        ],
    ],

    'repositories' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('repositories'),
        'name' => 'repositories',
        'attributes' => [
            Attribute::string(key: 'installationId', required: true),
            Attribute::string(key: 'installationInternalId'),
            Attribute::string(key: 'projectId', required: true),
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'providerRepositoryId', required: true),
            Attribute::string(key: 'resourceId', required: true),
            Attribute::string(key: 'resourceInternalId'),
            Attribute::string(key: 'resourceType', required: true),
            Attribute::string(key: 'providerPullRequestIds', size: 128, array: true),
            // Code review only: how hard its pull requests are reviewed (Appwrite\Reviews\Strength).
            Attribute::string(key: 'strength', size: 16, default: 'normal'),
        ],
        'indexes' => [
            Index::key(key: '_key_installationId', attributes: ['installationId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_installationInternalId', attributes: ['installationInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectInternalId', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectId', attributes: ['projectId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerRepositoryId', attributes: ['providerRepositoryId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resourceId', attributes: ['resourceId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resourceInternalId', attributes: ['resourceInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resourceType', attributes: ['resourceType'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_piid_riid_rt', attributes: ['projectInternalId', 'resourceInternalId', 'resourceType']),
        ],
    ],

    'vcsComments' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('vcsComments'),
        'name' => 'vcsComments',
        'attributes' => [
            Attribute::string(key: 'installationId', required: true),
            Attribute::string(key: 'installationInternalId'),
            Attribute::string(key: 'projectId', required: true),
            Attribute::string(key: 'projectInternalId', required: true),
            Attribute::string(key: 'providerRepositoryId', required: true),
            Attribute::string(key: 'providerCommentId', required: true),
            Attribute::string(key: 'providerPullRequestId', required: true),
            Attribute::string(key: 'providerBranch', required: true),
        ],
        'indexes' => [
            Index::key(key: '_key_installationId', attributes: ['installationId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_installationInternalId', attributes: ['installationInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectInternalId', attributes: ['projectInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_projectId', attributes: ['projectId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerRepositoryId', attributes: ['providerRepositoryId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerPullRequestId', attributes: ['providerPullRequestId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerBranch', attributes: ['providerBranch'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_piid_prid_rt', attributes: ['projectInternalId', 'providerRepositoryId']),
        ],
    ],

    'vcsCommentLocks' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('vcsCommentLocks'),
        'name' => 'vcsCommentLocks',
        'attributes' => [],
        'indexes' => []
    ],

    'reports' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reports'),
        'name' => 'Reports',
        'attributes' => [
            Attribute::id(key: 'projectInternalId', required: true),
            Attribute::string(key: 'projectId', required: true),
            Attribute::id(key: 'appInternalId'),
            Attribute::string(key: 'appId'),
            Attribute::string(key: 'type', size: 64, required: true),
            Attribute::string(key: 'title', size: 256, required: true),
            Attribute::text(key: 'summary', size: 65535, default: ''),
            // Resource type the report is about. Plural noun, e.g. databases, sites, urls.
            Attribute::string(key: 'targetType', size: 64, required: true),
            // Free-form target identifier (URL for lighthouse, resource ID for db).
            // Indexed by `_key_project_target` with an explicit prefix length.
            Attribute::text(key: 'target', size: 65535, required: true),
            // Category strings, e.g. 'performance', 'accessibility'. Native array
            // column — we never query on individual entries (MySQL JSON-array
            // indexes are weak), this is read+rewrite only.
            Attribute::string(key: 'categories', size: 64, array: true),
            // Virtual attribute — insights live in the `insights` collection
            // back-referenced by `reportInternalId`. The subQuery filter joins
            // them at read time.
            Attribute::text(key: 'insights', size: 65535, filters: ['subQueryReportInsights']),
            Attribute::datetime(key: 'analyzedAt'),
        ],
        'indexes' => [
            Index::key(key: '_key_project_app_type', attributes: ['projectInternalId', 'appInternalId', 'type']),
            Index::key(key: '_key_project_target', attributes: ['projectInternalId', 'appInternalId', 'targetType', 'target'], lengths: [null, null, null, 700]),
        ],
    ],

    'insights' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('insights'),
        'name' => 'Insights',
        'attributes' => [
            Attribute::id(key: 'projectInternalId', required: true),
            Attribute::string(key: 'projectId', required: true),
            Attribute::id(key: 'reportInternalId', required: true),
            Attribute::string(key: 'reportId', default: ''),
            Attribute::string(key: 'type', size: 64, required: true),
            Attribute::string(key: 'severity', size: 16, required: true),
            Attribute::string(key: 'status', size: 16, required: true, default: 'active'),
            Attribute::string(key: 'resourceType', size: 64, required: true),
            Attribute::string(key: 'resourceId', required: true),
            Attribute::id(key: 'resourceInternalId', required: true),
            Attribute::string(key: 'parentResourceType', size: 64, default: ''),
            Attribute::string(key: 'parentResourceId', default: ''),
            Attribute::id(key: 'parentResourceInternalId'),
            Attribute::string(key: 'title', size: 256, required: true),
            Attribute::text(key: 'summary', size: 65535, default: ''),
            Attribute::text(key: 'ctas', size: 65535, filters: [Filter::Json]),
            Attribute::datetime(key: 'analyzedAt'),
            Attribute::datetime(key: 'dismissedAt'),
            Attribute::string(key: 'dismissedBy', default: ''),
        ],
        'indexes' => [
            Index::key(key: '_key_project_report', attributes: ['projectInternalId', 'reportInternalId']),
            Index::key(key: '_key_project_resource', attributes: ['projectInternalId', 'resourceType', 'resourceId']),
            Index::key(key: '_key_project_parent_resource', attributes: ['projectInternalId', 'parentResourceType', 'parentResourceId']),
            Index::key(key: '_key_project_type', attributes: ['projectInternalId', 'type']),
            Index::key(key: '_key_project_severity', attributes: ['projectInternalId', 'severity']),
            Index::key(key: '_key_project_status', attributes: ['projectInternalId', 'status']),
            Index::key(key: '_key_project_dismissedAt', attributes: ['projectInternalId', 'dismissedAt'], orders: [OrderDirection::Asc, OrderDirection::Desc]),
        ],
    ],

];

// Organization API keys subquery
$platformCollections['teams']['attributes'][] = Attribute::string(key: 'keys', size: 16384, filters: ['subQueryOrganizationKeys']);

// Account API keys subquery
$platformCollections['users']['attributes'][] = Attribute::string(key: 'keys', size: 16384, filters: ['subQueryAccountKeys']);

return $platformCollections;
