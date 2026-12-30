<?php

namespace Appwrite\Migration\Version;

use Appwrite\Alert\Escalations;
use Appwrite\Alert\Monitors;
use Appwrite\Alert\Severity;
use Appwrite\Certificates\LetsEncrypt;
use Appwrite\Encryption\PlaintextRows;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Migration\Migration;
use Appwrite\OpenSSL\OpenSSL;
use Exception;
use Throwable;
use Utopia\Console\Console;
use Utopia\Database\Attribute;
use Utopia\Database\Attribute\Update as AttributeUpdate;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;
use Utopia\Migration\Resource;
use Utopia\Query\Schema\ColumnType;
use Utopia\System\System;

class V25 extends Migration
{
    /**
     * @throws Throwable
     */
    public function execute(): void
    {
        Console::info('Migrating collections');
        $this->migrateCollections();

        // The console migrates last, once the platform has projectKeys and projects.encryptionKeyVersion
        if ($this->project->getSequence() === Owner::CONSOLE_PROJECT) {
            Console::info('Migrating project keys');
            $this->migrateProjectKeys();

            // With the keys above, which the values are encrypted with
            Console::info('Encrypting webhook signature keys');
            $this->migrateSignatureKeys();
        }

        Console::info('Migrating buckets');
        $this->migrateBuckets();

        Console::info('Migrating documents');
        $this->forEachDocument($this->migrateDocument(...), self::DOCUMENT_COLLECTIONS);
    }

    /**
     * Give the console, then each project made before project keys, key version 1. A project's key and its
     * `encryptionKeyVersion` are written in one transaction that locks its row, so a delete waits or wins. A key
     * that already exists is kept if it opens, so a re-run finishes an interrupted one. A missing or wrong
     * `_APP_OPENSSL_KEY_V3` fails the migration.
     *
     * @throws \UnexpectedValueException When a key version 1 exists and does not open; it is never replaced
     */
    private function migrateProjectKeys(): void
    {
        $keys = new Keys($this->dbForPlatform, new Env());
        $this->ensureProjectKey($keys, $this->project);

        foreach ($this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->cursor('projects', batchSize: $this->limit)) as $project) {
            if ((int) $project->getAttribute('encryptionKeyVersion', 0) >= 1) {
                continue;
            }

            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->withTransaction(function () use ($keys, $project): void {
                $locked = $this->dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true);
                if ($locked->isEmpty()) {
                    return;
                }

                $this->ensureProjectKey($keys, $locked);

                if ((int) $locked->getAttribute('encryptionKeyVersion', 0) < 1) {
                    $this->dbForPlatform->updateDocument('projects', $locked->getId(), new Document([
                        'encryptionKeyVersion' => 1,
                    ]));
                }
            }));
        }
    }

    /**
     * Encrypt the webhook signature keys stored before the attribute was encrypted. One that is not is still read as it
     * is, so it does not fail the migration.
     */
    private function migrateSignatureKeys(): void
    {
        if ($this->dbForPlatform->findCollection('webhooks') === null) {
            return;
        }

        try {
            $result = (new PlaintextRows($this->dbForPlatform))->encrypt('webhooks', ['signatureKey']);
        } catch (\LogicException $error) {
            Console::warning('Webhook signature keys stay as they are: ' . $error->getMessage());

            return;
        }
        Console::log('Encrypted the signature keys of ' . $result['encrypted'] . ' webhooks');
        foreach ($result['skipped'] as $id => $reason) {
            Console::warning("Failed to encrypt the signature key of webhook {$id}: {$reason}");
        }
    }

    /**
     * Create the project's key version 1, or check that the one already stored opens.
     *
     * @throws \UnexpectedValueException When key version 1 exists and does not open
     */
    private function ensureProjectKey(Keys $keys, Document $project): void
    {
        // Read before the insert: a duplicate insert would abort the surrounding transaction on PostgreSQL
        $row = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $project->getSequence() . '-1'));
        if ($row->isEmpty()) {
            try {
                $keys->create($project, 1);

                return;
            } catch (Duplicate) {
                // Another server created it since the read: check it as an existing key
            }
        }

        try {
            $keys->get($project, 1);
        } catch (\RuntimeException $error) {
            throw new \UnexpectedValueException('Key version 1 of project ' . $project->getId() . ' exists and does not open.', previous: $error);
        }
    }

    /**
     * Migrate Collections.
     *
     * @return void
     * @throws Exception|Throwable
     */
    private function migrateCollections(): void
    {
        $projectInternalId = $this->project->getSequence();

        if (empty($projectInternalId)) {
            throw new Exception('Project ID is null');
        }

        $collectionType = match ($projectInternalId) {
            'console' => 'console',
            default => 'projects',
        };

        $collections = $this->collections[$collectionType];

        foreach ($collections as $collection) {
            $id = $collection['$id'];

            if (empty($id)) {
                continue;
            }

            Console::log("Migrating collection \"{$id}\"");

            $this->dbForProject->purgeCachedCollection($id);
            $this->dbForProject->purgeCachedDocument(Database::METADATA, $id);

            switch ($id) {
                case 'projects':
                    if ($collectionType === 'console') {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'onboarding');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"onboarding\" in collection {$id}: {$th->getMessage()}");
                        }

                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'prefs');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"prefs\" in collection {$id}: {$th->getMessage()}");
                        }

                        // The project key version new values encrypt with. A missing collection is created whole
                        // at startup and an existing attribute is skipped; any other failure propagates, since
                        // without it no project can record its key.
                        if ($this->dbForProject->findCollection($id) !== null) {
                            try {
                                $this->createAttributeFromCollection($this->dbForProject, $id, 'encryptionKeyVersion');
                            } catch (Duplicate) {
                            }
                        }

                        try {
                            $this->createIndexFromCollection($this->dbForProject, $id, '_key_accessedAt');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create index \"_key_accessedAt\" from {$id}: {$th->getMessage()}");
                        }

                        $attributes = \array_map(
                            fn (Attribute $attribute): string => $attribute->key,
                            $this->dbForProject->findCollection($id)?->attributes() ?? []
                        );
                        if (\in_array('devKeys', $attributes, true)) {
                            $this->dbForProject->deleteAttribute($id, 'devKeys');
                        }

                        if ($this->dbForProject->findCollection('devKeys') !== null) {
                            $this->dbForProject->deleteCollection('devKeys');
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'schedules':
                    if ($collectionType === 'console') {
                        foreach (['projectInternalId', 'interval'] as $attribute) {
                            try {
                                $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                            } catch (Throwable $th) {
                                Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                            }
                        }

                        $this->dbForProject->purgeCachedCollection($id);

                        $indexes = [
                            '_key_region_resourceType_projectInternalId_resourceId',
                            '_key_project_internal_id_region',
                        ];
                        foreach ($indexes as $index) {
                            try {
                                $this->createIndexFromCollection($this->dbForProject, $id, $index);
                            } catch (Throwable $th) {
                                Console::warning("Failed to create index \"{$index}\" from {$id}: {$th->getMessage()}");
                            }
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'notifications':
                    if ($collectionType === 'console') {
                        $attributes = ['teamId', 'teamInternalId', 'subjectType', 'subjectId', 'status'];
                        foreach ($attributes as $attribute) {
                            try {
                                $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                            } catch (Throwable $th) {
                                Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                            }
                        }

                        $this->dbForProject->purgeCachedCollection($id);

                        foreach (['_key_team', '_key_subject'] as $index) {
                            try {
                                $this->createIndexFromCollection($this->dbForProject, $id, $index);
                            } catch (Throwable $th) {
                                Console::warning("Failed to create index \"{$index}\" from {$id}: {$th->getMessage()}");
                            }
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'platforms':
                    if ($collectionType === 'console') {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'fingerprints');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"fingerprints\" in collection {$id}: {$th->getMessage()}");
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'installations':
                    if ($collectionType === 'console') {
                        foreach (['personalAccessToken', 'personalRefreshToken'] as $attribute) {
                            try {
                                $this->dbForProject->updateAttribute($id, $attribute, new AttributeUpdate(type: ColumnType::Text, size: Database::MAX_TEXT_BYTES));
                            } catch (Throwable $th) {
                                Console::warning("Failed to convert attribute \"{$attribute}\" to text in collection {$id}: {$th->getMessage()}");
                            }
                        }
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'reviewNewRepositories');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"reviewNewRepositories\" in collection {$id}: {$th->getMessage()}");
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'repositories':
                    if ($collectionType === 'console') {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'strength');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"strength\" in collection {$id}: {$th->getMessage()}");
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'webhooks':
                    // The encrypted password is about 1.4x its plaintext plus a 121-char wrapper, so the 255-char column
                    // only fit passwords of up to about 99 chars, well below the 2048 the API accepts.
                    if ($collectionType === 'console') {
                        try {
                            $this->dbForProject->updateAttribute($id, 'httpPass', new AttributeUpdate(type: ColumnType::Text, size: Database::MAX_TEXT_BYTES));
                        } catch (Throwable $th) {
                            Console::warning("Failed to convert attribute \"httpPass\" to text in collection {$id}: {$th->getMessage()}");
                        }
                        try {
                            // Text first: an encrypted key is longer than the one the column was made for
                            $this->dbForProject->updateAttribute($id, 'signatureKey', new AttributeUpdate(type: ColumnType::Text, size: Database::MAX_TEXT_BYTES));
                            $this->dbForProject->updateAttribute($id, 'signatureKey', new AttributeUpdate(filters: ['encrypt']));
                        } catch (Throwable $th) {
                            Console::warning("Failed to encrypt attribute \"signatureKey\" in collection {$id}: {$th->getMessage()}");
                        }
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'description');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"description\" in collection {$id}: {$th->getMessage()}");
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'tokens':
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_expire');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_expire\" from {$id}: {$th->getMessage()}");
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'challenges':
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_expire');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_expire\" from {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'passkey');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"passkey\" in collection {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'qr');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"qr\" in collection {$id}: {$th->getMessage()}");
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'authenticators':
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'identifier');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"identifier\" in collection {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_identifier');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_identifier\" from {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'name');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"name\" in collection {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'accessedAt');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"accessedAt\" in collection {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_accessedAt');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_accessedAt\" from {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'algorithm');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"algorithm\" in collection {$id}: {$th->getMessage()}");
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'transactions':
                    if ($collectionType === 'projects') {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'type');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"type\" in collection {$id}: {$th->getMessage()}");
                        }
                        try {
                            $this->createIndexFromCollection($this->dbForProject, $id, '_key_type');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create index \"_key_type\" from {$id}: {$th->getMessage()}");
                        }
                        $this->dbForProject->purgeCachedCollection($id);

                        try {
                            $cursor = null;
                            do {
                                $queries = [
                                    Query::isNull('type'),
                                    Query::limit($this->limit),
                                ];
                                if ($cursor !== null) {
                                    $queries[] = Query::cursorAfter($cursor);
                                }
                                $transactions = $this->dbForProject->find($id, $queries);
                                foreach ($transactions as $transaction) {
                                    try {
                                        $this->dbForProject->updateDocument($id, $transaction->getId(), new Document([
                                            'type' => DATABASE_TYPE_LEGACY,
                                        ]));
                                    } catch (Throwable $th) {
                                        Console::warning("Failed to backfill \"type\" for transaction {$transaction->getId()}: {$th->getMessage()}");
                                    }
                                    $cursor = $transaction;
                                }
                            } while (\count($transactions) === $this->limit);
                        } catch (Throwable $th) {
                            Console::warning("Failed to backfill \"type\" in collection {$id}: {$th->getMessage()}");
                        }
                    }
                    break;

                case 'databases':
                    if ($collectionType === 'projects') {
                        foreach (['status', 'description'] as $attribute) {
                            try {
                                $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                            } catch (Throwable $th) {
                                Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                            }
                        }
                        $this->dbForProject->purgeCachedCollection($id);

                        foreach ($this->documentsIterator($id) as $database) {
                            $databaseTable = 'database_' . $database->getSequence();
                            try {
                                $this->createAttributeFromCollection($this->dbForProject, $databaseTable, 'description', 'collections');
                            } catch (Throwable $th) {
                                Console::warning("Failed to create attribute \"description\" in collection {$databaseTable}: {$th->getMessage()}");
                            }
                            $this->dbForProject->purgeCachedCollection($databaseTable);
                        }

                        // Backfill existing databases so the stored value matches the intended default.
                        // Materialize the matched documents before updating any of them: updating
                        // "status" removes rows from the isNull() set, and the offset-based iterator
                        // would otherwise skip un-processed rows as the filtered set shrinks mid-scan.
                        $databases = \iterator_to_array($this->documentsIterator($id, [Query::isNull('status')]));
                        foreach ($databases as $database) {
                            try {
                                $this->dbForProject->updateDocument($id, $database->getId(), new Document([
                                    'status' => 'ready',
                                ]));
                            } catch (Throwable $th) {
                                Console::warning("Failed to backfill \"status\" for database {$database->getId()}: {$th->getMessage()}");
                            }
                        }
                    }
                    break;

                case 'functions':
                case 'sites':
                    if ($collectionType === 'projects') {
                        $attributes = ['providerBranches', 'providerPaths', 'description', 'providerComments', 'providerDeployments', 'providerStatuses'];
                        if ($id === 'sites') {
                            $attributes[] = 'scopes';
                        }
                        if ($id === 'functions') {
                            $attributes[] = 'interval';
                            $attributes[] = 'framework';
                        }
                        try {
                            $this->createAttributesFromCollection($this->dbForProject, $id, $attributes);
                        } catch (Throwable $th) {
                            Console::warning('Failed to create attributes "' . \implode(', ', $attributes) . "\" in collection {$id}: {$th->getMessage()}");
                        }

                        $this->dbForProject->purgeCachedCollection($id);
                        $this->dbForProject->purgeCachedDocument(Database::METADATA, $id);
                    }
                    break;

                case 'migrations':
                    if ($collectionType === 'projects') {
                        $attributes = [
                            'resourceInternalId',
                            'parentResourceId',
                            'parentResourceInternalId',
                            'parentResourceType',
                            'destinationResourceId',
                            'destinationResourceInternalId',
                            'destinationResourceType',
                        ];
                        try {
                            $this->createAttributesFromCollection($this->dbForProject, $id, $attributes);
                        } catch (Throwable $th) {
                            Console::warning('Failed to create attributes "' . \implode(', ', $attributes) . "\" in collection {$id}: {$th->getMessage()}");
                        }

                        $indexes = [
                            '_key_resourceType',
                            '_key_resourceInternalId',
                            '_key_parentResourceId',
                            '_key_parentResourceType',
                            '_key_parentResourceInternalId',
                            '_key_destinationResourceId',
                            '_key_destinationResourceInternalId',
                            '_key_destinationResourceType',
                        ];
                        foreach ($indexes as $index) {
                            try {
                                $this->createIndexFromCollection($this->dbForProject, $id, $index);
                            } catch (Throwable $th) {
                                Console::warning("Failed to create index \"{$index}\" from {$id}: {$th->getMessage()}");
                            }
                        }

                        $this->dbForProject->purgeCachedCollection($id);
                    }
                    break;

                case 'deployments':
                    if ($collectionType === 'projects') {
                        try {
                            $this->createIndexFromCollection($this->dbForProject, $id, '_key_commitHash_branch');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create index \"_key_commitHash_branch\" from {$id}: {$th->getMessage()}");
                        }

                        $this->dbForProject->purgeCachedCollection($id);
                    }
                    break;

                case 'teams':
                    // Added for custom team photos
                    foreach (['photoId', 'photoSize'] as $attribute) {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                        }
                    }
                    // Added for active teams
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'accessedAt');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"accessedAt\" in collection {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_accessedAt');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_accessedAt\" from {$id}: {$th->getMessage()}");
                    }

                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'users':
                    // Added in V23. An install whose V23 users step failed, or one that
                    // upgraded straight from 1.8.x, arrives here without them and every
                    // user write fails with Unknown attribute: "emailCanonical".
                    $attributes = [
                        'emailCanonical',
                        'emailIsFree',
                        'emailIsDisposable',
                        'emailIsCorporate',
                        'emailIsCanonical',
                    ];
                    try {
                        $this->createAttributesFromCollection($this->dbForProject, $id, $attributes);
                    } catch (Throwable $th) {
                        Console::warning('Failed to create attributes "' . \implode(', ', $attributes) . "\" in collection {$id}: {$th->getMessage()}");
                    }

                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'passwordPwned');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"passwordPwned\" in collection {$id}: {$th->getMessage()}");
                    }

                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_passwordPwned');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_passwordPwned\" from {$id}: {$th->getMessage()}");
                    }

                    // Added in 2.4.0 for custom user photos, and in 2.7.0 for alert email opt-outs
                    foreach (['photoId', 'photoSize', 'alertsUnsubscribed'] as $attribute) {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                        }
                    }

                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'identities':
                    foreach (['photo', 'providerIdToken'] as $attribute) {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                        }
                    }

                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'sessions':
                    // Added in 2.0.0: the GeoIP record stored on every session.
                    $attributes = [
                        'continentCode',
                        'latitude',
                        'longitude',
                        'timeZone',
                        'weatherCode',
                        'postalCode',
                        'autonomousSystemNumber',
                        'autonomousSystemOrganization',
                        'connectionType',
                        'connectionUsageType',
                        'connectionOrganization',
                        'isp',
                    ];
                    try {
                        $this->createAttributesFromCollection($this->dbForProject, $id, $attributes);
                    } catch (Throwable $th) {
                        Console::warning('Failed to create attributes "' . \implode(', ', $attributes) . "\" in collection {$id}: {$th->getMessage()}");
                    }

                    // Added in 2.8.0 for account switching: the device a session belongs to.
                    $deviceAttributes = ['deviceInternalId', 'deviceId'];
                    try {
                        $this->createAttributesFromCollection($this->dbForProject, $id, $deviceAttributes);
                    } catch (Throwable $th) {
                        Console::warning('Failed to create attributes "' . \implode(', ', $deviceAttributes) . "\" in collection {$id}: {$th->getMessage()}");
                    }

                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_device');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create index \"_key_device\" from {$id}: {$th->getMessage()}");
                    }

                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'devices':
                    // Added in 2.8.0 for account switching.
                    // On shared tables the collection is global: created with a project's tenant, its
                    // metadata row would belong to that project only and be missing for every other one.
                    $tenant = $this->dbForProject->getTenant();
                    if ($this->dbForProject->hasSharedTables()) {
                        $this->dbForProject->setTenant(null);
                    }
                    try {
                        $this->createCollection('devices');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create collection \"devices\": {$th->getMessage()}");
                    } finally {
                        $this->dbForProject->setTenant($tenant);
                    }

                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'attributes':
                case 'indexes':
                case 'variables':
                    if ($collectionType === 'projects') {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'description');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"description\" in collection {$id}: {$th->getMessage()}");
                        }
                        $this->dbForProject->purgeCachedCollection($id);
                    }
                    break;

                case 'keys':
                    if ($collectionType === 'console') {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'description');
                        } catch (Throwable $th) {
                            Console::warning("Failed to create attribute \"description\" in collection {$id}: {$th->getMessage()}");
                        }
                        $this->dbForProject->purgeCachedCollection($id);
                    }
                    break;

                case 'transfers':
                    if ($collectionType === 'console') {
                        $this->createCollection($id);
                    }
                    break;

                case 'presenceLogs':
                    // Added in 1.9.5 and created only by V24, which an install that ran the 1.9.6
                    // migration or upgraded straight from 1.8.x never ran. createCollection() is a
                    // no-op when it already exists and creates it with connections when it doesn't;
                    // the attribute-add then covers installs that have it from V24 without the column.
                    // A Duplicate means createCollection already made the row with connections; any
                    // other failure propagates so the version is not recorded with a missing attribute.
                    $this->createCollection($id);
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'connections');
                    } catch (Duplicate) {
                        // createCollection already made the row with connections; nothing to add.
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'videos':
                case 'videosTimelines':
                case 'videosRenditions':
                case 'videosRenditionsSegments':
                case 'videosProfiles':
                case 'videosCaptions':
                case 'videosCaptionsSegments':
                case 'videosDrmProviders':
                case 'videosDrmKeys':
                case 'reviews':
                case 'reviewFindings':
                case 'reviewEvents':
                case 'reviewChats':
                case 'reviewLearnings':
                case 'reviewUsage':
                    // Videos are new in 2.6.0, reviews in 2.7.0, DRM providers and keys after 2.8.2.
                    // All are created even when the feature is disabled, so turning it on later
                    // needs no migration, and the document pass visits them regardless.
                    // On shared tables the collection is global: created with a project's tenant, its
                    // metadata row would belong to that project only and be missing for every other one.
                    $tenant = $this->dbForProject->getTenant();
                    if ($this->dbForProject->hasSharedTables()) {
                        $this->dbForProject->setTenant(null);
                    }
                    try {
                        // An install already on 2.7 has the collection, and gets the attributes
                        // added to it since created on their own.
                        $existed = $this->dbForProject->findCollection($id) !== null;
                        $this->createCollection($id);
                        if ($existed && $id === 'reviews') {
                            foreach (['strength', 'providerPullRequestAuthor'] as $attribute) {
                                try {
                                    $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                                } catch (Throwable $th) {
                                    Console::warning("Failed to create attribute \"{$attribute}\" in collection {$id}: {$th->getMessage()}");
                                }
                            }
                        }
                        // Indexes added since for review performance. An existing index is skipped.
                        $index = match ($id) {
                            'reviews' => '_key_status_createdAt',
                            'reviewFindings' => '_key_reviewInternalId_status',
                            default => null,
                        };
                        if ($existed && $index !== null) {
                            try {
                                $this->createIndexFromCollection($this->dbForProject, $id, $index);
                            } catch (Duplicate) {
                            }
                            $this->dbForProject->purgeCachedCollection($id);
                        }
                        // Attributes added to video collections since they were created:
                        // segment bytes, and after 2.8.2 a video's protection and the
                        // encryption of a rendition. An existing attribute is skipped; a
                        // second migrate hits that path.
                        $added = match ($id) {
                            'videosRenditionsSegments' => 'size',
                            'videos' => 'protection',
                            'videosRenditions' => 'encryption',
                            default => null,
                        };
                        if ($existed && $added !== null) {
                            try {
                                $this->createAttributeFromCollection($this->dbForProject, $id, $added);
                            } catch (Duplicate) {
                            }
                            $this->dbForProject->purgeCachedCollection($id);
                        }
                    } finally {
                        $this->dbForProject->setTenant($tenant);
                    }
                    break;

                case 'monitors':
                case 'monitorAlerts':
                case 'escalations':
                    // New in 2.7.0. Platform collections, so only the console project visits them.
                    $this->createCollection($id);
                    // Created before monitors had a severity or an escalation, or alerts were acknowledged or escalated.
                    $attributes = match ($id) {
                        'monitorAlerts' => ['severity', 'acknowledgedAt', 'acknowledgedBy', 'acknowledgedByName', 'escalationId', 'escalationSteps', 'escalationUserIds', 'escalationRepeat', 'escalationStep', 'escalationRound', 'escalatesAt'],
                        'monitors' => ['severity', 'escalationId', 'monitorId'],
                        'escalations' => ['escalationId'],
                        default => [],
                    };
                    foreach ($attributes as $attribute) {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, $attribute);
                        } catch (Duplicate) {
                        }
                    }
                    $indexes = match ($id) {
                        'monitors' => ['_key_escalationId', '_key_monitorId_project'],
                        'escalations' => ['_key_escalationId_team'],
                        default => [],
                    };
                    foreach ($indexes as $index) {
                        try {
                            $this->createIndexFromCollection($this->dbForProject, $id, $index);
                        } catch (Duplicate) {
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'rules':
                    // The latest DNS record checks from verification, shown on proxy rules and read from
                    // ruleRecords. An existing attribute is skipped; any other failure propagates, since
                    // without it no rule shows its checks.
                    if ($collectionType === 'console' && $this->dbForProject->findCollection($id) !== null) {
                        try {
                            $this->createAttributeFromCollection($this->dbForProject, $id, 'records');
                        } catch (Duplicate) {
                        }
                        $this->dbForProject->purgeCachedCollection($id);
                    }
                    break;

                case 'ruleRecords':
                    // New with the DNS record checks. A platform collection, so only the console project visits it.
                    $this->createCollection($id);
                    // What each region saw, added after the collection. An existing attribute is skipped;
                    // any other failure propagates, since without it no check can be stored.
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'regions');
                    } catch (Duplicate) {
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'projectKeys':
                    // Each project's wrapped data keys. A platform collection, so only the console project visits it.
                    $this->createCollection($id);
                    break;

                case 'pushLedger':
                    // Added in 2.3.0 for every project; an install upgraded from 2.2.0
                    // has no table yet, and migrating its documents fails without one.
                    $this->createCollection($id);
                    // Ledger rows are bound to their topic instance. Rows written before the
                    // binding keep a null topicInternalId and are never replayed; the age-based
                    // prune removes them. NULLs are distinct under the unique index, so they never
                    // block a publish. A failure other than an existing attribute or index
                    // propagates, since publishing needs the attribute and the instance-scoped index.
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'topicInternalId');
                    } catch (Duplicate) {
                    }
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_topicInternalId_sequence');
                    } catch (Duplicate) {
                    }
                    try {
                        $this->dbForProject->deleteIndex($id, '_key_topic_sequence');
                    } catch (NotFound) {
                    }
                    try {
                        $this->dbForProject->deleteIndex($id, '_key_message_topic');
                    } catch (NotFound) {
                    }
                    try {
                        $this->createIndexFromCollection($this->dbForProject, $id, '_key_message_topicInternalId');
                    } catch (Duplicate) {
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'buckets':
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'description');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"description\" in collection {$id}: {$th->getMessage()}");
                    }
                    try {
                        $this->createAttributeFromCollection($this->dbForProject, $id, 'stripMetadata');
                    } catch (Throwable $th) {
                        Console::warning("Failed to create attribute \"stripMetadata\" in collection {$id}: {$th->getMessage()}");
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'topics':
                    // Added in 2.3.0 for the push broker, which increments sequence on publish.
                    $attributes = [
                        'sequence',
                        'qos',
                        'expiry',
                        'description',
                    ];
                    try {
                        $this->createAttributesFromCollection($this->dbForProject, $id, $attributes);
                    } catch (Throwable $th) {
                        Console::warning('Failed to create attributes "' . \implode(', ', $attributes) . "\" in collection {$id}: {$th->getMessage()}");
                    }

                    $this->dbForProject->purgeCachedCollection($id);
                    break;

                case 'certificates':
                    // The certificate's expiry and its provider's renewal state, shown on proxy rules.
                    // Attributes that exist are skipped, and a console without the collection has
                    // nothing to add to; any other failure propagates, since without them the
                    // worker silently drops both on every write.
                    if ($collectionType === 'console' && $this->dbForProject->findCollection($id) !== null) {
                        $this->createAttributesFromCollection($this->dbForProject, $id, ['expireDate', 'status']);
                        $this->dbForProject->purgeCachedCollection($id);

                        // A certificate issued before this release has no expiry, so maintenance would
                        // never check it as it nears expiry. Read it from the certificate in storage.
                        $letsEncrypt = new LetsEncrypt(System::getEnv('_APP_EMAIL_CERTIFICATES', System::getEnv('_APP_SYSTEM_SECURITY_EMAIL_ADDRESS', '')));
                        foreach ($this->dbForProject->cursor($id, [Query::isNull('expireDate')], batchSize: 100) as $certificate) {
                            $expireDate = $letsEncrypt->getCertificateExpiry($certificate->getAttribute('domain', ''), null);
                            if ($expireDate !== null) {
                                $this->dbForProject->updateDocument($id, $certificate->getId(), new Document(['expireDate' => $expireDate]));
                            }
                        }
                    }
                    $this->dbForProject->purgeCachedCollection($id);
                    break;
            }
        }

        if ($collectionType === 'console' && $this->dbForProject->findCollection('monitors') !== null) {
            $this->migrateMonitorIds();
        }

        if ($collectionType === 'console' && $this->dbForProject->findCollection('escalations') !== null) {
            $this->migrateEscalationIds();
        }
    }

    /**
     * Escalation IDs were global, so one organization's ID was refused to every other
     * one, which told them it was taken. Each is now stored under an ID scoped to its
     * organization and keeps the chosen ID in `escalationId`, which monitors and alerts
     * already name it by. The rename keeps `$sequence`. One whose ID the organization
     * took again after IDs were scoped is moved to `legacy-<sequence>` instead, so it
     * stays reachable rather than hidden behind the new one. Escalations already moved are
     * skipped, so a failed run can be repeated; it throws after the last escalation
     * when any failed, so the migration is not recorded as done.
     */
    private function migrateEscalationIds(): void
    {
        $sequence = null;
        $failures = 0;

        do {
            $queries = [Query::orderAsc('$sequence'), Query::limit($this->limit)];
            if ($sequence !== null) {
                $queries[] = Query::greaterThan('$sequence', $sequence);
            }
            $escalations = $this->dbForProject->find('escalations', $queries);

            foreach ($escalations as $escalation) {
                $sequence = $escalation->getSequence();
                if ((string) $escalation->getAttribute('escalationId', '') !== '') {
                    continue;
                }

                $old = $escalation->getId();
                $teamInternalId = (string) $escalation->getAttribute('teamInternalId', '');

                try {
                    $this->moveEscalation($old, $teamInternalId, $old, (string) $escalation->getAttribute('search', ''));
                } catch (Duplicate) {
                    // The organization created an escalation with this ID after IDs were scoped, and monitors naming
                    // the ID reach that one now. This one keeps a chosen ID of its own, derived from its sequence so
                    // a rerun picks the same one, and stays reachable for the organization to repoint monitors to it.
                    $renamed = 'legacy-' . $escalation->getSequence();
                    try {
                        $this->moveEscalation($old, $teamInternalId, $renamed, \implode(' ', \array_filter([$renamed, (string) $escalation->getAttribute('name', '')], fn (string $part) => $part !== '')));
                        Console::warning("Escalation \"{$old}\" of organization \"{$escalation->getAttribute('teamId')}\" is now \"{$renamed}\": the organization created another escalation with its ID before it was moved, and monitors naming \"{$old}\" use that one.");
                    } catch (Throwable $th) {
                        Console::warning("Failed to move escalation \"{$old}\" to \"{$renamed}\" after its ID was taken in the organization: {$th->getMessage()}");
                        $failures++;
                    }
                } catch (Throwable $th) {
                    Console::warning("Failed to move escalation \"{$old}\" to its organization-scoped ID: {$th->getMessage()}");
                    $failures++;
                }
            }
        } while (\count($escalations) === $this->limit);

        if ($failures > 0) {
            throw new Exception("Failed to move {$failures} escalation(s) to organization-scoped IDs; run the migration again to retry them.");
        }
    }

    /**
     * Renames the escalation stored under `$old` to the scoped ID of `$escalationId` in its organization, keeping `$sequence`.
     *
     * @throws Duplicate when the organization already has an escalation with that ID
     */
    private function moveEscalation(string $old, string $teamInternalId, string $escalationId, string $search): void
    {
        $this->dbForProject->updateDocument('escalations', $old, new Document([
            '$id' => Escalations::id($teamInternalId, $escalationId),
            'escalationId' => $escalationId,
            'search' => $search,
        ]));
    }

    /**
     * Monitor IDs were global; each is now stored under an ID scoped to its project,
     * or its team for a monitor without one, and keeps the chosen ID in `monitorId`.
     * The rename keeps `$sequence`, which alerts join on, and runs after every
     * collection is migrated so `schedules` and `users` hold their attributes. Every
     * step is skipped once done, so a failed run can be repeated; it throws after the
     * last monitor when any step failed, so the migration is not recorded as done.
     */
    private function migrateMonitorIds(): void
    {
        /** @var array<string, string> $stored chosen ID to stored ID, the oldest monitor first, as opt-outs named it */
        $stored = [];
        $sequence = null;
        $failures = 0;

        do {
            $queries = [Query::orderAsc('$sequence'), Query::limit($this->limit)];
            if ($sequence !== null) {
                $queries[] = Query::greaterThan('$sequence', $sequence);
            }
            $monitors = $this->dbForProject->find('monitors', $queries);

            foreach ($monitors as $monitor) {
                $sequence = $monitor->getSequence();
                $monitorId = (string) $monitor->getAttribute('monitorId', '');
                $old = $monitor->getId();

                if ($monitorId === '') {
                    $monitorId = $old;
                    $new = Monitors::id(Monitors::scope($monitor), $old);

                    try {
                        $monitor = $this->dbForProject->updateDocument('monitors', $old, new Document([
                            '$id' => $new,
                            'monitorId' => $old,
                        ]));
                    } catch (Duplicate) {
                        Console::warning("Monitor \"{$old}\" of project \"{$monitor->getAttribute('projectId')}\" is disabled: a monitor with its ID was created in the project before it was moved.");
                        $this->disableMonitor($monitor);
                        continue;
                    } catch (Throwable $th) {
                        Console::warning("Failed to move monitor \"{$old}\" to \"{$new}\": {$th->getMessage()}");
                        $failures++;
                        continue;
                    }
                }

                $stored[$monitorId] ??= $monitor->getId();

                try {
                    $this->moveSchedules($monitor, $monitorId);
                } catch (Throwable $th) {
                    Console::warning("Failed to move the schedule of monitor \"{$monitorId}\" to \"{$monitor->getId()}\": {$th->getMessage()}");
                    $failures++;
                }
            }
        } while (\count($monitors) === $this->limit);

        if ($stored !== []) {
            // A user's opt-outs name monitors by ID, next to whole types.
            try {
                foreach ($this->dbForProject->cursor('users', [Query::isNotNull('alertsUnsubscribed')], batchSize: $this->limit) as $user) {
                    $unsubscribed = $user->getAttribute('alertsUnsubscribed', []);
                    $moved = \array_map(fn (string $entry): string => $stored[$entry] ?? $entry, $unsubscribed);
                    if ($moved !== $unsubscribed) {
                        $this->dbForProject->updateDocument('users', $user->getId(), new Document(['alertsUnsubscribed' => $moved]));
                    }
                }
            } catch (Throwable $th) {
                Console::warning('Failed to move alert opt-outs to the new monitor IDs: ' . $th->getMessage());
                $failures++;
            }
        }

        if ($failures > 0) {
            throw new Exception("Failed {$failures} step(s) of moving monitors to project-scoped IDs; run the migration again to retry them.");
        }
    }

    /**
     * Points the monitor's schedule at its stored ID. Moving `resourceUpdatedAt` makes a
     * running scheduler pick the change up, and `active` undoes a stop the worker made
     * while the monitor could not be found under its old ID.
     */
    private function moveSchedules(Document $monitor, string $monitorId): void
    {
        foreach ($this->monitorSchedules($monitor, [$monitorId, $monitor->getId()]) as $schedule) {
            if ($schedule->getAttribute('resourceId') === $monitor->getId()) {
                continue;
            }
            $this->dbForProject->updateDocument('schedules', $schedule->getId(), new Document([
                'resourceId' => $monitor->getId(),
                'active' => (bool) $monitor->getAttribute('enabled', false),
                'resourceUpdatedAt' => DateTime::now(),
            ]));
        }
    }

    /**
     * The monitor's schedules among those naming any of `$resourceIds`.
     *
     * @param list<string> $resourceIds
     * @return array<Document>
     */
    private function monitorSchedules(Document $monitor, array $resourceIds): array
    {
        return $this->dbForProject->find('schedules', [
            Query::equal('region', [(string) $monitor->getAttribute('region')]),
            Query::equal('resourceType', [SCHEDULE_RESOURCE_TYPE_MONITOR]),
            Query::equal('projectId', [(string) $monitor->getAttribute('projectId', '')]),
            Query::equal('resourceId', $resourceIds),
        ]);
    }

    /**
     * Stops a monitor that cannot take its scoped ID, so it does not go on evaluating unseen.
     */
    private function disableMonitor(Document $monitor): void
    {
        try {
            $this->dbForProject->updateDocument('monitors', $monitor->getId(), new Document(['enabled' => false]));
            foreach ($this->monitorSchedules($monitor, [$monitor->getId()]) as $schedule) {
                $this->dbForProject->updateDocument('schedules', $schedule->getId(), new Document([
                    'active' => false,
                    'resourceUpdatedAt' => DateTime::now(),
                ]));
            }
        } catch (Throwable $th) {
            Console::warning("Failed to disable monitor \"{$monitor->getId()}\": {$th->getMessage()}");
        }
    }

    /**
     * Added in 2.0.0: the virtual folder a file lives in. A bucket created
     * before then has no column, so every upload into it drops "folder".
     */
    private function migrateBuckets(): void
    {
        if ($this->dbForProject->findCollection('buckets') === null) {
            return;
        }

        foreach ($this->dbForProject->cursor('buckets', batchSize: 25) as $bucket) {
            $id = "bucket_{$bucket->getSequence()}";
            Console::log("Migrating bucket \"{$bucket->getId()}\" ({$bucket->getAttribute('name')})");

            $this->dbForProject->purgeCachedCollection($id);

            try {
                $this->createAttributesFromCollection($this->dbForProject, $id, ['folder'], 'files');
            } catch (Throwable $th) {
                Console::warning("Failed to create attribute \"folder\" in collection {$id}: {$th->getMessage()}");
            }

            try {
                $this->createIndexFromCollection($this->dbForProject, $id, '_key_folder', 'files');
            } catch (Throwable $th) {
                Console::warning("Failed to create index \"_key_folder\" from {$id}: {$th->getMessage()}");
            }

            $this->dbForProject->purgeCachedCollection($id);
            $this->dbForProject->purgeCachedDocument(Database::METADATA, $id);
        }
    }

    /**
     * The collections migrateDocument() changes: keep the two in step. Reading only these spares
     * large installs a pass over every execution, session and log on each upgrade.
     */
    private const array DOCUMENT_COLLECTIONS = ['projects', 'monitors', 'monitorAlerts', 'keys', 'functions', 'sites', 'migrations'];

    protected function migrateDocument(Document $document): Document
    {
        if ($document->getCollection() === 'projects') {
            // Before 1.9 each provider secret was encrypted on its own; 1.9 stores it as a plain string.
            $providers = $document->getAttribute('oAuthProviders', []);
            foreach ($providers as $key => $secret) {
                if (!\str_ends_with($key, 'Secret') || !\is_array($secret) || !isset($secret['version'])) {
                    continue;
                }

                $decrypted = OpenSSL::decrypt($secret['data'], $secret['method'], System::getEnv('_APP_OPENSSL_KEY_V' . $secret['version']), 0, \hex2bin($secret['iv']), \hex2bin($secret['tag']));
                if ($decrypted === false) {
                    Console::warning("Failed to decrypt \"{$key}\" of project {$document->getId()}");
                    continue;
                }
                $providers[$key] = $decrypted;
            }
            $document->setAttribute('oAuthProviders', $providers);

            return $document;
        }

        // A column added to existing rows leaves them null, not at its default.
        if (\in_array($document->getCollection(), ['monitors', 'monitorAlerts'], true)) {
            if (empty($document->getAttribute('severity'))) {
                $document->setAttribute('severity', Severity::Warning->value);
            }

            return $document;
        }

        if (\in_array($document->getCollection(), ['keys', 'functions', 'sites'], true)) {
            $retired = ['devKeys.read', 'devKeys.write', 'assistant.read'];
            $scopes = $document->getAttribute('scopes', []);
            if (\is_array($scopes) && \array_intersect($scopes, $retired) !== []) {
                $scopes = \array_values(\array_diff($scopes, $retired));
                $document->setAttribute('scopes', $scopes);
            }

            // Organization keys reached escalations through `monitors.*` before escalations had their own scopes.
            if (\is_array($scopes) && $document->getAttribute('resourceType') === 'teams') {
                $granted = \array_keys(\array_intersect(['escalations.read' => 'monitors.read', 'escalations.write' => 'monitors.write'], $scopes));
                $missing = \array_diff($granted, $scopes);
                if ($missing !== []) {
                    $document->setAttribute('scopes', \array_values(\array_merge($scopes, $missing)));
                }
            }

            return $document;
        }

        if ($document->getCollection() !== 'migrations') {
            return $document;
        }

        $resourceId = (string) $document->getAttribute('resourceId', '');
        $parentResourceId = (string) $document->getAttribute('parentResourceId', '');
        $parentResourceType = '';
        $split = false;

        if ($parentResourceId === '') {
            if (!\str_contains($resourceId, ':')) {
                return $document;
            }

            [$parentResourceId, $resourceId] = \explode(':', $resourceId, 2);
            if ($parentResourceId === '' || $resourceId === '') {
                return $document;
            }

            $parentResourceType = (string) $document->getAttribute('resourceType', '');
            $split = true;
        }

        if ($resourceId === '') {
            return $document;
        }

        $internalIds = $this->resolveInternalIds($parentResourceId, $resourceId, $document);
        if (
            $split
            && (!isset($internalIds['parentResourceInternalId']) || !isset($internalIds['resourceInternalId']))
        ) {
            return $document;
        }

        if ($split) {
            $document
                ->setAttribute('resourceId', $resourceId)
                ->setAttribute('resourceType', Resource::TYPE_COLLECTION)
                ->setAttribute('parentResourceId', $parentResourceId);

            if ($parentResourceType !== '') {
                $document->setAttribute('parentResourceType', $parentResourceType);
            }
        }

        if (
            (string) $document->getAttribute('parentResourceInternalId', '') === ''
            && isset($internalIds['parentResourceInternalId'])
        ) {
            $document->setAttribute('parentResourceInternalId', $internalIds['parentResourceInternalId']);
        }
        if (
            (string) $document->getAttribute('resourceInternalId', '') === ''
            && isset($internalIds['resourceInternalId'])
        ) {
            $document->setAttribute('resourceInternalId', $internalIds['resourceInternalId']);
        }

        return $document;
    }

    /**
     * @return array{parentResourceInternalId?: string, resourceInternalId?: string}
     */
    protected function resolveInternalIds(string $parentResourceId, string $resourceId, Document $migration): array
    {
        try {
            $database = $this->dbForProject->getDocument('databases', $parentResourceId);
            if (
                $database->isEmpty()
                || $database->getSequence() === ''
                || !$this->predatesMigration($database, $migration)
            ) {
                return [];
            }
        } catch (Throwable $th) {
            Console::warning("Failed to resolve parent internal ID for migration {$migration->getId()}: {$th->getMessage()}");
            return [];
        }

        $internalIds = [
            'parentResourceInternalId' => (string) $database->getSequence(),
        ];

        try {
            $resource = $this->dbForProject->getDocument('database_' . $database->getSequence(), $resourceId);
            if (
                !$resource->isEmpty()
                && $resource->getSequence() !== ''
                && $this->predatesMigration($resource, $migration)
            ) {
                $internalIds['resourceInternalId'] = (string) $resource->getSequence();
            }
        } catch (Throwable $th) {
            Console::warning("Failed to resolve resource internal ID for migration {$migration->getId()}: {$th->getMessage()}");
        }

        return $internalIds;
    }

    /**
     * A resource created after the migration is a reused public ID, not the
     * generation the historical migration operated on.
     */
    protected function predatesMigration(Document $resource, Document $migration): bool
    {
        $resourceCreatedAt = \strtotime($resource->getCreatedAt() ?? '');
        $migrationCreatedAt = \strtotime($migration->getCreatedAt() ?? '');

        if ($resourceCreatedAt === false || $migrationCreatedAt === false) {
            return false;
        }

        return $resourceCreatedAt <= $migrationCreatedAt;
    }
}
