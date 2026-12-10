<?php

use Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Filter;
use Utopia\Database\Id;
use Utopia\Database\Index;
use Utopia\Database\IntegerWidth;
use Utopia\Query\OrderDirection;

return [
    'databases' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('databases'),
        'name' => 'Databases',
        'attributes' => [
            Attribute::string(key: 'name', size: 256, required: true),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::boolean(key: 'enabled', default: true),
            Attribute::string(key: 'search', size: 16384),
            Attribute::string(key: 'originalId'),
            Attribute::string(key: 'type', size: 128, default: 'tablesdb'),
            Attribute::string(key: 'database', size: 2000),
            Attribute::string(key: 'status', size: 16),
        ],
        'indexes' => [
            Index::fulltext(key: '_fulltext_search', attributes: ['search']),
            Index::key(key: '_key_name', attributes: ['name'], lengths: [256], orders: [OrderDirection::Asc]),
        ],
    ],

    'attributes' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('attributes'),
        'name' => 'Attributes',
        'attributes' => [
            Attribute::string(key: 'databaseInternalId', required: true),
            Attribute::string(key: 'databaseId', required: true),
            Attribute::string(key: 'collectionInternalId', required: true),
            Attribute::string(key: 'collectionId', required: true),
            Attribute::string(key: 'key'),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::string(key: 'type', size: 256),
            Attribute::string(key: 'status', size: 16),
            Attribute::string(key: 'error', size: 2048),
            Attribute::integer(key: 'size'),
            Attribute::boolean(key: 'required'),
            Attribute::string(key: 'default', size: 16384, filters: ['casting']),
            Attribute::boolean(key: 'signed'),
            Attribute::boolean(key: 'array'),
            Attribute::string(key: 'format', size: 64),
            Attribute::string(key: 'formatOptions', size: 16384, default: new stdClass(), filters: [Filter::Json, 'range', 'enum']),
            Attribute::string(key: 'filters', size: 64, array: true),
            Attribute::string(key: 'options', size: 16384, filters: [Filter::Json]),
        ],
        'indexes' => [
            Index::key(key: '_key_db_collection', attributes: ['databaseInternalId', 'collectionInternalId'], lengths: [Database::LENGTH_KEY, Database::LENGTH_KEY], orders: [OrderDirection::Asc, OrderDirection::Asc]),
        ],
    ],

    'indexes' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('indexes'),
        'name' => 'Indexes',
        'attributes' => [
            Attribute::string(key: 'databaseInternalId', required: true),
            Attribute::string(key: 'databaseId', required: true),
            Attribute::string(key: 'collectionInternalId', required: true),
            Attribute::string(key: 'collectionId', required: true),
            Attribute::string(key: 'key'),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::string(key: 'type', size: 16),
            Attribute::string(key: 'status', size: 16),
            Attribute::string(key: 'error', size: 2048),
            Attribute::string(key: 'attributes', array: true),
            Attribute::integer(key: 'lengths', array: true),
            Attribute::string(key: 'orders', size: 4, array: true),
        ],
        'indexes' => [
            Index::key(key: '_key_db_collection', attributes: ['databaseInternalId', 'collectionInternalId'], lengths: [Database::LENGTH_KEY, Database::LENGTH_KEY], orders: [OrderDirection::Asc, OrderDirection::Asc]),
        ],
    ],

    'functions' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('functions'),
        'name' => 'Functions',
        'attributes' => [
            Attribute::string(key: 'execute', size: 128, array: true),
            Attribute::string(key: 'name', size: 2048),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::boolean(key: 'enabled', required: true),
            Attribute::boolean(key: 'live', required: true),
            Attribute::string(key: 'installationId'),
            Attribute::string(key: 'installationInternalId'),
            Attribute::string(key: 'providerRepositoryId'),
            Attribute::string(key: 'repositoryId'),
            Attribute::string(key: 'repositoryInternalId'),
            Attribute::string(key: 'providerBranch'),
            Attribute::string(key: 'providerRootDirectory'),
            Attribute::boolean(key: 'providerSilentMode', default: false),
            Attribute::boolean(key: 'providerComments', default: true),
            Attribute::boolean(key: 'providerDeployments', default: true),
            Attribute::boolean(key: 'providerStatuses', default: true),
            Attribute::boolean(key: 'logging', required: true),
            Attribute::string(key: 'runtime', size: 2048),
            Attribute::integer(key: 'deploymentRetention', default: 0),
            Attribute::string(key: 'deploymentInternalId'),
            Attribute::string(key: 'deploymentId'),
            Attribute::datetime(key: 'deploymentCreatedAt'),
            Attribute::string(key: 'latestDeploymentId'),
            Attribute::string(key: 'latestDeploymentInternalId'),
            Attribute::datetime(key: 'latestDeploymentCreatedAt'),
            Attribute::string(key: 'latestDeploymentStatus', size: 16, default: ''),
            Attribute::string(key: 'vars', size: 16384, filters: ['subQueryVariables']),
            Attribute::string(key: 'varsProject', size: 16384, filters: ['subQueryProjectVariables']),
            Attribute::string(key: 'events', size: 256, array: true),
            Attribute::string(key: 'scheduleInternalId'),
            Attribute::string(key: 'scheduleId'),
            Attribute::string(key: 'schedule', size: 128),
            Attribute::integer(key: 'interval', signed: false, default: 0),
            Attribute::integer(key: 'timeout'),
            Attribute::string(key: 'search', size: 16384),
            Attribute::string(key: 'version', size: 8, default: 'v5'),
            Attribute::string(key: 'entrypoint', size: 16384),
            Attribute::string(key: 'commands', size: 16384),
            Attribute::string(key: 'framework', size: 2048, default: ''),
            // At the moment, always empty (no runtime supports it yet)
            Attribute::string(key: 'startCommand', size: 20000),
            Attribute::string(key: 'specification', size: 128, default: APP_COMPUTE_SPECIFICATION_DEFAULT),
            Attribute::string(key: 'buildSpecification', size: 128, default: APP_COMPUTE_SPECIFICATION_DEFAULT),
            Attribute::string(key: 'runtimeSpecification', size: 128, default: APP_COMPUTE_SPECIFICATION_DEFAULT),
            Attribute::string(key: 'scopes', default: [], array: true),
            Attribute::string(key: 'providerBranches', size: 128, default: [], array: true),
            Attribute::string(key: 'providerPaths', size: 128, default: [], array: true),
        ],
        'indexes' => [
            Index::fulltext(key: '_key_search', attributes: ['search']),
            Index::key(key: '_key_name', attributes: ['name'], lengths: [256], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_enabled', attributes: ['enabled'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_installationId', attributes: ['installationId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_installationInternalId', attributes: ['installationInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerRepositoryId', attributes: ['providerRepositoryId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_repositoryId', attributes: ['repositoryId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_repositoryInternalId', attributes: ['repositoryInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_runtime', attributes: ['runtime'], lengths: [64], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentId', attributes: ['deploymentId'], orders: [OrderDirection::Asc]),
        ],
    ],

    'sites' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('sites'),
        'name' => 'Sites',
        'attributes' => [
            Attribute::string(key: 'name', size: 2048),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::boolean(key: 'enabled', required: true),
            Attribute::boolean(key: 'live', required: true),
            Attribute::string(key: 'installationId'),
            Attribute::string(key: 'installationInternalId'),
            Attribute::string(key: 'providerRepositoryId'),
            Attribute::string(key: 'repositoryId'),
            Attribute::string(key: 'repositoryInternalId'),
            Attribute::string(key: 'providerBranch'),
            Attribute::string(key: 'providerRootDirectory'),
            Attribute::boolean(key: 'providerSilentMode', default: false),
            Attribute::boolean(key: 'providerComments', default: true),
            Attribute::boolean(key: 'providerDeployments', default: true),
            Attribute::boolean(key: 'providerStatuses', default: true),
            Attribute::boolean(key: 'logging', required: true),
            Attribute::string(key: 'framework', size: 2048),
            Attribute::string(key: 'outputDirectory', size: 16384),
            Attribute::string(key: 'buildCommand', size: 16384),
            Attribute::string(key: 'installCommand', size: 16384),
            Attribute::string(key: 'startCommand', size: 20000),
            Attribute::string(key: 'fallbackFile', size: 16384),
            Attribute::integer(key: 'deploymentRetention', default: 0),
            Attribute::string(key: 'deploymentInternalId'),
            Attribute::string(key: 'deploymentId'),
            Attribute::datetime(key: 'deploymentCreatedAt'),
            // File ID from 'screenshots' Console bucket
            Attribute::string(key: 'deploymentScreenshotLight', size: 32),
            // File ID from 'screenshots' Console bucket
            Attribute::string(key: 'deploymentScreenshotDark', size: 32),
            Attribute::string(key: 'latestDeploymentId'),
            Attribute::string(key: 'latestDeploymentInternalId'),
            Attribute::datetime(key: 'latestDeploymentCreatedAt'),
            Attribute::string(key: 'latestDeploymentStatus', size: 16, default: ''),
            Attribute::string(key: 'vars', size: 16384, filters: ['subQueryVariables']),
            Attribute::string(key: 'varsProject', size: 16384, filters: ['subQueryProjectVariables']),
            Attribute::integer(key: 'timeout'),
            Attribute::string(key: 'search', size: 16384),
            Attribute::string(key: 'specification', size: 128, default: APP_COMPUTE_SPECIFICATION_DEFAULT),
            Attribute::string(key: 'buildSpecification', size: 128, default: APP_SITES_BUILD_SPECIFICATION_DEFAULT),
            Attribute::string(key: 'runtimeSpecification', size: 128, default: APP_COMPUTE_SPECIFICATION_DEFAULT),
            Attribute::string(key: 'buildRuntime', size: 2048, required: true, default: ''),
            // ssr or static; named this way as it's a term in SSR frameworks
            Attribute::string(key: 'adapter', size: 16, default: ''),
            Attribute::string(key: 'scopes', default: [], array: true),
            Attribute::string(key: 'providerBranches', size: 128, default: [], array: true),
            Attribute::string(key: 'providerPaths', size: 128, default: [], array: true),
        ],
        'indexes' => [
            Index::fulltext(key: '_key_search', attributes: ['search']),
            Index::key(key: '_key_name', attributes: ['name'], lengths: [256], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_enabled', attributes: ['enabled'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_installationId', attributes: ['installationId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_installationInternalId', attributes: ['installationInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_providerRepositoryId', attributes: ['providerRepositoryId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_repositoryId', attributes: ['repositoryId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_repositoryInternalId', attributes: ['repositoryInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_framework', attributes: ['framework'], lengths: [64], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_deploymentId', attributes: ['deploymentId'], orders: [OrderDirection::Asc]),
        ],
    ],

    'deployments' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('deployments'),
        'name' => 'Deployments',
        'attributes' => [
            Attribute::string(key: 'resourceInternalId'),
            Attribute::string(key: 'resourceId'),
            Attribute::string(key: 'resourceType'),
            Attribute::string(key: 'entrypoint', size: 2048),
            Attribute::string(key: 'buildCommands', size: 16384),
            Attribute::string(key: 'startCommand', size: 20000),
            Attribute::string(key: 'buildOutput', size: 16384),
            Attribute::string(key: 'sourcePath', size: 16384),
            Attribute::string(key: 'type', size: 2048, required: true),
            Attribute::string(key: 'installationId'),
            Attribute::string(key: 'installationInternalId'),
            Attribute::string(key: 'providerRepositoryId'),
            Attribute::string(key: 'repositoryId'),
            Attribute::string(key: 'repositoryInternalId'),
            Attribute::string(key: 'providerRepositoryName'),
            Attribute::string(key: 'providerRepositoryOwner'),
            Attribute::string(key: 'providerRepositoryUrl'),
            Attribute::string(key: 'providerCommitHash'),
            Attribute::string(key: 'providerCommitAuthorUrl'),
            Attribute::string(key: 'providerCommitAuthor'),
            Attribute::string(key: 'providerCommitMessage'),
            Attribute::string(key: 'providerCommitUrl'),
            Attribute::string(key: 'providerBranch'),
            Attribute::string(key: 'providerBranchUrl'),
            Attribute::string(key: 'providerRootDirectory'),
            Attribute::string(key: 'providerCommentId', size: 2048),
            Attribute::integer(key: 'sourceSize', width: IntegerWidth::Bits64, signed: false),
            // https://tools.ietf.org/html/rfc4288#section-4.2
            Attribute::string(key: 'sourceMetadata', size: 16384, filters: [Filter::Json]),
            Attribute::integer(key: 'sourceChunksTotal', signed: false),
            Attribute::integer(key: 'sourceChunksUploaded', signed: false),
            Attribute::boolean(key: 'activate', default: false),
            // File ID from 'screenshots' Console bucket
            Attribute::string(key: 'screenshotLight', size: 32),
            // File ID from 'screenshots' Console bucket
            Attribute::string(key: 'screenshotDark', size: 32),
            Attribute::datetime(key: 'buildStartedAt'),
            Attribute::datetime(key: 'buildEndedAt'),
            Attribute::integer(key: 'buildDuration', signed: false),
            Attribute::integer(key: 'buildSize', width: IntegerWidth::Bits64, signed: false),
            Attribute::integer(key: 'totalSize', width: IntegerWidth::Bits64, signed: false),
            Attribute::string(key: 'status', size: 16, default: 'waiting'),
            Attribute::string(key: 'buildPath', size: 16384, default: ''),
            Attribute::string(key: 'buildLogs', size: APP_LOG_LENGTH_LIMIT, default: ''),
            // ssr or static; named this way as it's a term in SSR frameworks
            Attribute::string(key: 'adapter', size: 16, default: ''),
            Attribute::string(key: 'fallbackFile', size: 16384),
        ],
        'indexes' => [
            Index::key(key: '_key_resource', attributes: ['resourceId'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resource_type', attributes: ['resourceType'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_sourceSize', attributes: ['sourceSize'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_buildSize', attributes: ['buildSize'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_totalSize', attributes: ['totalSize'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_buildDuration', attributes: ['buildDuration'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_activate', attributes: ['activate'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_type', attributes: ['type'], lengths: [32], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_status', attributes: ['status'], lengths: [16], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resourceId_resourceType', attributes: ['resourceId', 'resourceType']),
            Index::key(key: '_key_resource_internal_id', attributes: ['resourceInternalId']),
            Index::key(key: '_key_commitHash_branch', attributes: ['providerCommitHash', 'providerBranch', '$sequence']),
        ],
    ],

    'variables' => [
        '$collection' => Database::METADATA,
        '$id' => 'variables',
        'name' => 'variables',
        'attributes' => [
            Attribute::string(key: 'resourceType', size: 100, required: true),
            Attribute::string(key: 'resourceInternalId'),
            Attribute::string(key: 'resourceId'),
            Attribute::string(key: 'key'),
            Attribute::string(key: 'description', size: 1024, default: ''),
            Attribute::string(key: 'value', size: 8192, required: true, filters: ['encrypt']),
            Attribute::boolean(key: 'secret', default: false),
            Attribute::string(key: 'search', size: 16384),
        ],
        'indexes' => [
            Index::key(key: '_key_resourceInternalId', attributes: ['resourceInternalId'], lengths: [Database::LENGTH_KEY]),
            Index::key(key: '_key_resourceType', attributes: ['resourceType'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resourceId_resourceType', attributes: ['resourceId', 'resourceType'], lengths: [Database::LENGTH_KEY, 100], orders: [OrderDirection::Asc, OrderDirection::Asc]),
            Index::unique(key: '_key_uniqueKey', attributes: ['resourceId', 'key', 'resourceType'], lengths: [Database::LENGTH_KEY, Database::LENGTH_KEY, 100], orders: [OrderDirection::Asc, OrderDirection::Asc, OrderDirection::Asc]),
            Index::key(key: '_key_key', attributes: ['key'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::fulltext(key: '_fulltext_search', attributes: ['search']),
            Index::key(key: '_key_resource_internal_id_resource_type', attributes: ['resourceInternalId', 'resourceType']),
        ],
    ],

    'migrations' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('migrations'),
        'name' => 'Migrations',
        'attributes' => [
            Attribute::string(key: 'status', required: true),
            Attribute::string(key: 'stage', required: true),
            // reduce size
            Attribute::string(key: 'source', size: 8192, required: true),
            // make true after patch script
            Attribute::string(key: 'destination'),
            Attribute::string(key: 'credentials', size: 65536, default: [], filters: [Filter::Json, 'encrypt']),
            Attribute::string(key: 'options', size: 65536, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'resources', required: true, default: [], array: true),
            Attribute::string(key: 'statusCounters', size: 3000, required: true, filters: [Filter::Json]),
            Attribute::string(key: 'resourceData', size: 131070, required: true, filters: [Filter::Json]),
            Attribute::string(key: 'errors', size: 1_000_000, required: true, array: true),
            Attribute::string(key: 'search', size: 16384),
            Attribute::string(key: 'resourceId'),
            Attribute::string(key: 'resourceInternalId'),
            Attribute::string(key: 'resourceType'),
            Attribute::string(key: 'parentResourceId'),
            Attribute::string(key: 'parentResourceInternalId'),
            Attribute::string(key: 'parentResourceType'),
            Attribute::string(key: 'destinationResourceId'),
            Attribute::string(key: 'destinationResourceInternalId'),
            Attribute::string(key: 'destinationResourceType'),
        ],
        'indexes' => [
            Index::key(key: '_key_status', attributes: ['status'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_stage', attributes: ['stage'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_source', attributes: ['source'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resource_id', attributes: ['resourceId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Desc]),
            Index::key(key: '_key_resourceType', attributes: ['resourceType'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_resourceInternalId', attributes: ['resourceInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_parentResourceId', attributes: ['parentResourceId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_parentResourceType', attributes: ['parentResourceType'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_parentResourceInternalId', attributes: ['parentResourceInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_destinationResourceId', attributes: ['destinationResourceId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_destinationResourceInternalId', attributes: ['destinationResourceInternalId'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_destinationResourceType', attributes: ['destinationResourceType'], lengths: [Database::LENGTH_KEY], orders: [OrderDirection::Asc]),
            Index::fulltext(key: '_fulltext_search', attributes: ['search']),
        ],
    ],

    'resourceTokens' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('resourceTokens'),
        'name' => 'Resource Tokens',
        'attributes' => [
            Attribute::string(key: 'resourceId', required: true),
            Attribute::string(key: 'resourceInternalId', required: true),
            Attribute::string(key: 'resourceType', size: 100, required: true),
            Attribute::string(key: 'secret', size: 512, required: true, filters: ['encrypt']),
            Attribute::datetime(key: 'expire'),
            Attribute::datetime(key: 'accessedAt'),
        ],
        'indexes' => [
            Index::key(key: '_key_expiry_date', attributes: ['expire'], orders: [OrderDirection::Asc]),
            Index::key(key: '_key_accessedAt', attributes: ['accessedAt']),
            Index::key(key: '_key_resourceInternalId_resourceType', attributes: ['resourceInternalId', 'resourceType']),
        ],
    ],

    'transactions' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('transactions'),
        'name' => 'Transactions',
        'attributes' => [
            // pending | committing | committed | failed
            Attribute::string(key: 'status', size: 16, default: 'pending'),
            Attribute::integer(key: 'operations', required: true, default: 0, signed: false),
            Attribute::datetime(key: 'expiresAt', required: true),
            Attribute::string(key: 'type', size: 32, default: DATABASE_TYPE_LEGACY),
        ],
        'indexes' => [
            Index::key(key: '_key_expiresAt', attributes: ['expiresAt'], orders: [OrderDirection::Desc]),
            Index::key(key: '_key_type', attributes: ['type'], orders: [OrderDirection::Asc]),
        ],
    ],

    'transactionLogs' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('transactionLogs'),
        'name' => 'Transaction Logs',
        'attributes' => [
            Attribute::string(key: 'transactionInternalId', required: true),
            Attribute::string(key: 'databaseInternalId', required: true),
            Attribute::string(key: 'collectionInternalId', required: true),
            Attribute::string(key: 'documentId'),
            // create | update | upsert | increment | decrement | delete | bulkCreate | bulkUpdate | bulkUpsert | bulkDelete
            Attribute::string(key: 'action', size: 32, required: true),
            // Allow large payloads for bulk operations
            Attribute::string(
                key: 'data',
                size: 5_000_000,
                required: true,
                filters: [Filter::Json],
            ),
        ],
        'indexes' => [
            Index::key(key: '_key_transaction', attributes: ['transactionInternalId']),
        ],
    ],

    'videos' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videos'),
        'name' => 'Videos',
        'attributes' => [
            Attribute::string(key: 'bucketId'),
            Attribute::string(key: 'bucketInternalId'),
            Attribute::string(key: 'fileId'),
            Attribute::string(key: 'fileInternalId'),
            Attribute::string(key: 'name', size: 2048),
            Attribute::integer(key: 'size', width: IntegerWidth::Bits64, signed: false),
            Attribute::boolean(key: 'captionsExtracted', default: false),
            // Timeline job state: pending, started, ready, skipped (no video
            // track) or error, with the user-facing reason on error.
            Attribute::string(key: 'timelineStatus'),
            Attribute::string(key: 'timelineError', size: 2048),
            Attribute::string(key: 'format'),
            Attribute::integer(key: 'duration', width: IntegerWidth::Bits64, signed: false),
            Attribute::integer(key: 'width', signed: false),
            Attribute::integer(key: 'height', signed: false),
            Attribute::string(key: 'aspectRatio'),
            Attribute::string(key: 'videoCodec'),
            Attribute::string(key: 'videoFormat'),
            Attribute::string(key: 'videoFormatProfile'),
            Attribute::integer(key: 'videoBitRate', width: IntegerWidth::Bits64, signed: false),
            Attribute::string(key: 'videoFrameRateMode'),
            Attribute::string(key: 'videoFrameRate'),
            Attribute::string(key: 'audioCodec'),
            Attribute::string(key: 'audioFormat'),
            Attribute::integer(key: 'audioBitRate', width: IntegerWidth::Bits64, signed: false),
            Attribute::string(key: 'audioSampleRate'),
            Attribute::string(key: 'search', size: 16384),
            // Populated when the video is read. The filter queries the child rows; nothing is stored.
            Attribute::text(key: 'renditions', size: 65535, filters: ['subQueryRenditions']),
            Attribute::text(key: 'captions', size: 65535, filters: ['subQueryCaptions']),
            // none or drm. A drm video is encrypted and plays only with a licence.
            Attribute::string(key: 'protection', size: 16, default: 'none'),
        ],
        'indexes' => [
            Index::key(key: '_key_bucket_file', attributes: ['bucketId', 'fileId']),
            Index::fulltext(key: '_key_search', attributes: ['search']),
        ],
    ],

    'videosTimelines' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosTimelines'),
        'name' => 'Videos Timelines',
        'attributes' => [
            Attribute::string(key: 'videoId', required: true),
            Attribute::string(key: 'videoInternalId', required: true),
            Attribute::string(key: 'name'),
            Attribute::string(key: 'path', size: 2048),
            Attribute::integer(key: 'size', width: IntegerWidth::Bits64, signed: false, default: 0),
        ],
        'indexes' => [
            Index::unique(key: '_key_video_name', attributes: ['videoId', 'name']),
            Index::key(key: '_key_videoInternalId', attributes: ['videoInternalId']),
        ],
    ],

    'videosRenditions' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosRenditions'),
        'name' => 'Videos Renditions',
        'attributes' => [
            Attribute::string(key: 'videoId', required: true),
            Attribute::string(key: 'videoInternalId', required: true),
            Attribute::string(key: 'profileId'),
            Attribute::string(key: 'profileInternalId'),
            Attribute::string(key: 'name'),
            Attribute::datetime(key: 'startedAt'),
            Attribute::datetime(key: 'endedAt'),
            Attribute::string(key: 'path', size: 2048),
            Attribute::string(key: 'targetDuration'),
            Attribute::integer(key: 'width', signed: false),
            Attribute::integer(key: 'height', signed: false),
            Attribute::integer(key: 'videoBitRate', width: IntegerWidth::Bits64, signed: false),
            Attribute::integer(key: 'audioBitRate', width: IntegerWidth::Bits64, signed: false),
            // Holds the parsed HLS stream list or the full DASH MPD, so this needs
            // room well beyond the 4096 the original schema allowed.
            Attribute::string(key: 'metadata', size: 65535, filters: [Filter::Json]),
            Attribute::string(key: 'status'),
            // User-facing reason when status is error or aborted; internal
            // detail stays on the worker span.
            Attribute::string(key: 'error', size: 2048),
            Attribute::string(key: 'progress'),
            Attribute::string(key: 'output', required: true),
            // Snapshot of the profile codec at create time so playback does
            // not follow a later profile edit.
            Attribute::string(key: 'codec'),
            // cenc or cbcs, empty in the clear. Snapshot of the video's protection at
            // create time, so the worker encrypts exactly what the row it claimed says.
            Attribute::string(key: 'encryption', size: 16, default: ''),
            // Bytes of this rendition on the videos device. StatsResources
            // sums it into the videos.storage gauge.
            Attribute::integer(key: 'size', width: IntegerWidth::Bits64, signed: false, default: 0),
            // Populated when the rendition is read, ordered by $sequence. Nothing is stored.
            Attribute::text(key: 'segments', size: 65535, filters: ['subQueryRenditionSegments']),
        ],
        'indexes' => [
            Index::unique(key: '_key_video_output_profile', attributes: ['videoId', 'output', 'profileId']),
            Index::key(key: '_key_videoInternalId', attributes: ['videoInternalId']),
            Index::key(key: '_key_status', attributes: ['status']),
            Index::key(key: '_key_status_updatedAt', attributes: ['status', '$updatedAt']),
        ],
    ],

    'videosRenditionsSegments' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosRenditionsSegments'),
        'name' => 'Videos Renditions Segments',
        'attributes' => [
            Attribute::string(key: 'renditionId', required: true),
            Attribute::string(key: 'renditionInternalId', required: true),
            Attribute::string(key: 'fileName', required: true),
            Attribute::string(key: 'path', size: 2048, required: true),
            Attribute::string(key: 'duration'),
            Attribute::integer(key: 'streamId', signed: false, default: 0),
            Attribute::integer(key: 'isInit', signed: false, default: 0),
            // Bytes of this segment on the videos device.
            Attribute::integer(key: 'size', width: IntegerWidth::Bits64, signed: false, default: 0),
        ],
        'indexes' => [
            Index::key(key: '_key_renditionId', attributes: ['renditionId']),
            Index::key(key: '_key_renditionInternalId_stream', attributes: ['renditionInternalId', 'streamId']),
        ],
    ],

    'videosProfiles' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosProfiles'),
        'name' => 'Videos Profiles',
        'attributes' => [
            Attribute::string(key: 'name', size: 128),
            Attribute::integer(key: 'videoBitRate', width: IntegerWidth::Bits64, signed: false),
            Attribute::integer(key: 'audioBitRate', width: IntegerWidth::Bits64, signed: false),
            Attribute::integer(key: 'width', signed: false),
            Attribute::integer(key: 'height', signed: false),
            Attribute::string(key: 'codec'),
            Attribute::string(key: 'search', size: 16384),
        ],
        'indexes' => [
            Index::unique(key: '_key_profile', attributes: ['width', 'height', 'videoBitRate', 'audioBitRate', 'codec']),
            Index::fulltext(key: '_key_search', attributes: ['search']),
        ],
    ],

    'videosCaptions' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosCaptions'),
        'name' => 'Videos Captions',
        'attributes' => [
            Attribute::string(key: 'videoId', required: true),
            Attribute::string(key: 'videoInternalId', required: true),
            Attribute::string(key: 'bucketId'),
            Attribute::string(key: 'bucketInternalId'),
            Attribute::string(key: 'fileId'),
            Attribute::string(key: 'fileInternalId'),
            Attribute::string(key: 'path', size: 2048),
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'code'),
            Attribute::boolean(key: 'default', default: false),
            Attribute::string(key: 'targetDuration'),
            Attribute::string(key: 'status'),
            Attribute::string(key: 'error', size: 2048),
            Attribute::integer(key: 'size', width: IntegerWidth::Bits64, signed: false, default: 0),
            // Populated when the caption is read, ordered by $sequence. Nothing is stored.
            Attribute::text(key: 'segments', size: 65535, filters: ['subQueryCaptionSegments']),
        ],
        'indexes' => [
            Index::key(key: '_key_videoId', attributes: ['videoId']),
            Index::key(key: '_key_videoInternalId', attributes: ['videoInternalId']),
            Index::key(key: '_key_status', attributes: ['status']),
            Index::key(key: '_key_status_updatedAt', attributes: ['status', '$updatedAt']),
        ],
    ],

    'videosCaptionsSegments' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosCaptionsSegments'),
        'name' => 'Videos Captions Segments',
        'attributes' => [
            Attribute::string(key: 'captionId', required: true),
            Attribute::string(key: 'captionInternalId', required: true),
            Attribute::string(key: 'fileName', required: true),
            Attribute::string(key: 'path', size: 2048, required: true),
            Attribute::string(key: 'duration'),
        ],
        'indexes' => [
            Index::key(key: '_key_captionId', attributes: ['captionId']),
            Index::key(key: '_key_captionInternalId', attributes: ['captionInternalId']),
        ],
    ],

    // DRM accounts a project connects, one row per provider type.
    'videosDrmProviders' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosDrmProviders'),
        'name' => 'Videos DRM Providers',
        'attributes' => [
            Attribute::string(key: 'name', size: 128),
            // The adapter this row configures: widevine, playready, fairplay or clearkey.
            Attribute::string(key: 'provider', size: 64, required: true),
            Attribute::boolean(key: 'enabled', default: false),
            // Secrets only. Never part of a response model, queue message or event.
            Attribute::string(key: 'credentials', size: 16384, default: [], filters: [Filter::Json, 'encrypt']),
            // Settings that are safe to read back: endpoint, signer, licence duration.
            Attribute::string(key: 'options', size: 16384, default: [], filters: [Filter::Json]),
            Attribute::string(key: 'search', size: 16384),
        ],
        'indexes' => [
            // One row per provider type per project.
            Index::unique(key: '_key_provider', attributes: ['provider']),
            Index::fulltext(key: '_key_search', attributes: ['search']),
        ],
    ],

    // Content keys of protected videos. Kept apart from videos and renditions, whose
    // documents travel whole through the queue and realtime.
    'videosDrmKeys' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('videosDrmKeys'),
        'name' => 'Videos DRM Keys',
        'attributes' => [
            Attribute::string(key: 'videoId', required: true),
            Attribute::string(key: 'videoInternalId', required: true),
            // cenc or cbcs. One key per video per scheme, shared by every rendition and track.
            Attribute::string(key: 'scheme', size: 16, required: true),
            // Key ID, 32 hex characters. Public: it appears in manifests.
            Attribute::string(key: 'kid', size: 32, required: true),
            // The content key, 32 hex characters before encryption.
            Attribute::string(key: 'value', size: 512, required: true, filters: ['encrypt']),
            // cbcs only, 32 hex characters. Not a secret: every init segment carries it,
            // which is why it is stored in the clear, like a file's openSSLIV.
            Attribute::string(key: 'iv', size: 32),
            // The provider that issued the key. Empty when Appwrite generated it.
            Attribute::string(key: 'providerId'),
            Attribute::string(key: 'providerInternalId'),
        ],
        'indexes' => [
            // On the internal ID: a video recreated under the same custom ID must not find the old key.
            Index::unique(key: '_key_video_scheme', attributes: ['videoInternalId', 'scheme']),
        ],
    ],

    // Code reviews of a repository's pull requests. Appwrite queues them; the review service
    // (appwrite/hansi) runs them and reports progress and results back.
    'reviews' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reviews'),
        'name' => 'Reviews',
        'attributes' => [
            // The `repositories` row (platform database) that turned reviews on.
            Attribute::string(key: 'repositoryId', required: true),
            Attribute::string(key: 'repositoryInternalId', required: true),
            Attribute::string(key: 'providerRepositoryId', required: true),
            Attribute::string(key: 'providerRepositoryOwner'),
            Attribute::string(key: 'providerRepositoryName'),
            Attribute::string(key: 'providerPullRequestId', required: true),
            // GitHub login of who opened the pull request. Empty for reviews queued before it was kept.
            Attribute::string(key: 'providerPullRequestAuthor'),
            // The head the review was queued for, replaced by the head it actually reviews. Empty
            // for a mention until it starts: it reviews whatever the head is then.
            Attribute::string(key: 'providerCommitHash', size: 64),
            Attribute::string(key: 'providerBaseCommitHash', size: 64),
            // opened, synchronize, retry or mention.
            Attribute::string(key: 'trigger', size: 32, required: true),
            Attribute::string(key: 'providerCommentId'),
            // queued, processing, completed, skipped, failed or superseded (a newer review of the
            // pull request was queued before this one started).
            Attribute::string(key: 'status', size: 16, required: true),
            Attribute::string(key: 'verdict', size: 32),
            Attribute::string(key: 'tier', size: 8),
            Attribute::string(key: 'tierReason', size: 2048),
            Attribute::text(key: 'summary', size: 65535),
            // What each changed file does, as [{path, change}].
            Attribute::string(key: 'walkthrough', size: 65535, default: [], filters: [Filter::Json]),
            // Why a review was skipped or failed, shown to the project's users.
            Attribute::string(key: 'reason', size: 2048),
            Attribute::string(key: 'providerReviewId'),
            // The repository's strength when the review was queued: what it runs and is billed at.
            Attribute::string(key: 'strength', size: 16, default: 'normal'),
            Attribute::datetime(key: 'startedAt'),
            Attribute::datetime(key: 'completedAt'),
        ],
        'indexes' => [
            Index::key(key: '_key_repository_pullRequest_status', attributes: ['repositoryInternalId', 'providerPullRequestId', 'status']),
            // Public filters go by the repository's public id, not its internal one.
            Index::key(key: '_key_repositoryId_pullRequest', attributes: ['repositoryId', 'providerPullRequestId']),
            Index::key(key: '_key_status', attributes: ['status']),
            // Completed reviews of a range, newest first: what review performance is computed from.
            Index::key(key: '_key_status_createdAt', attributes: ['status', '$createdAt']),
        ],
    ],

    'reviewFindings' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reviewFindings'),
        'name' => 'Review Findings',
        'attributes' => [
            Attribute::string(key: 'reviewId', required: true),
            Attribute::string(key: 'reviewInternalId', required: true),
            Attribute::string(key: 'path', size: 2048, required: true),
            Attribute::integer(key: 'startLine', signed: false, required: true),
            Attribute::integer(key: 'endLine', signed: false, required: true),
            Attribute::string(key: 'severity', size: 16, required: true),
            Attribute::string(key: 'category', size: 64, required: true),
            Attribute::string(key: 'title', size: 1024, required: true),
            Attribute::text(key: 'body', size: 65535, required: true),
            // A replacement for the lines, offered as a GitHub suggestion.
            Attribute::text(key: 'suggestion', size: 65535),
            // posted (open on the pull request), dropped (never posted), resolved (fixed by a later
            // commit) or dismissed (settled in its thread or by a maintainer).
            Attribute::string(key: 'status', size: 16, default: 'posted'),
            // Why it was dropped, resolved or dismissed.
            Attribute::string(key: 'dropReason', size: 2048),
            // The comment the finding was posted as, the root of its thread. Empty when it was
            // listed in the review body instead.
            Attribute::string(key: 'providerCommentId'),
        ],
        'indexes' => [
            Index::key(key: '_key_reviewInternalId', attributes: ['reviewInternalId']),
            // The findings of many reviews but the dropped ones, for review performance.
            Index::key(key: '_key_reviewInternalId_status', attributes: ['reviewInternalId', 'status']),
        ],
    ],

    // Team preferences the reviewer was asked to remember in a conversation, per repository.
    'reviewLearnings' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reviewLearnings'),
        'name' => 'Review Learnings',
        'attributes' => [
            Attribute::string(key: 'repositoryId', required: true),
            Attribute::string(key: 'repositoryInternalId', required: true),
            Attribute::text(key: 'body', size: 65535, required: true),
            // GitHub login of who asked, and the comment they asked in.
            Attribute::string(key: 'author', required: true),
            Attribute::string(key: 'sourceUrl', size: 2048),
        ],
        'indexes' => [
            Index::key(key: '_key_repositoryInternalId', attributes: ['repositoryInternalId']),
        ],
    ],

    // The agent's trace, step by step, for following a review live.
    'reviewEvents' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reviewEvents'),
        'name' => 'Review Events',
        'attributes' => [
            Attribute::string(key: 'reviewId', required: true),
            Attribute::string(key: 'reviewInternalId', required: true),
            Attribute::string(key: 'type', size: 64, required: true),
            Attribute::datetime(key: 'time', required: true),
            Attribute::string(key: 'data', size: 65535, default: new stdClass(), filters: [Filter::Json]),
        ],
        'indexes' => [
            Index::key(key: '_key_reviewInternalId', attributes: ['reviewInternalId']),
        ],
    ],

    // Comments the review service was asked to answer, one row per GitHub comment: the row's
    // $id is chat-<commentId>, so a redelivered webhook cannot queue a second answer.
    'reviewChats' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reviewChats'),
        'name' => 'Review Chats',
        'attributes' => [
            Attribute::string(key: 'repositoryId', required: true),
            Attribute::string(key: 'repositoryInternalId', required: true),
            Attribute::string(key: 'providerPullRequestId', required: true),
            Attribute::string(key: 'providerCommentId', required: true),
            // issue (the pull request conversation) or review (a review thread).
            Attribute::string(key: 'kind', size: 16, required: true),
            Attribute::string(key: 'author', required: true),
        ],
        'indexes' => [
            Index::key(key: '_key_repositoryInternalId_pullRequest', attributes: ['repositoryInternalId', 'providerPullRequestId']),
        ],
    ],

    // One row per model call, for metering what a review or a chat answer cost.
    'reviewUsage' => [
        '$collection' => Id::custom(Database::METADATA),
        '$id' => Id::custom('reviewUsage'),
        'name' => 'Review Usage',
        'attributes' => [
            // reviews or reviewChats.
            Attribute::string(key: 'resourceType', size: 32, required: true),
            Attribute::string(key: 'resourceId', required: true),
            Attribute::string(key: 'resourceInternalId', required: true),
            // review, verify, subagent, chat, ...
            Attribute::string(key: 'role', size: 32, required: true),
            Attribute::string(key: 'provider', size: 64, required: true),
            Attribute::string(key: 'model', size: 128, required: true),
            Attribute::integer(key: 'inputTokens', width: IntegerWidth::Bits64, signed: false, default: 0),
            Attribute::integer(key: 'outputTokens', width: IntegerWidth::Bits64, signed: false, default: 0),
            Attribute::integer(key: 'cachedInputTokens', width: IntegerWidth::Bits64, signed: false, default: 0),
            Attribute::integer(key: 'reasoningTokens', width: IntegerWidth::Bits64, signed: false, default: 0),
            // Milliseconds.
            Attribute::integer(key: 'duration', width: IntegerWidth::Bits64, signed: false, default: 0),
        ],
        'indexes' => [
            Index::key(key: '_key_resource', attributes: ['resourceType', 'resourceInternalId']),
        ],
    ],
];
