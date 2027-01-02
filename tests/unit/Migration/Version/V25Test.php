<?php

declare(strict_types=1);

namespace Tests\Unit\Migration\Version;

use Appwrite\Alert\Escalations;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Migration\Version\V25;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Index;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Migration\Resource;

final class V25Test extends TestCase
{
    private string|false $masterKey = false;

    protected function setUp(): void
    {
        // The console's run gives the console its key, which needs the master key
        $this->masterKey = \getenv('_APP_OPENSSL_KEY_V3');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));
    }

    protected function tearDown(): void
    {
        \putenv($this->masterKey === false ? '_APP_OPENSSL_KEY_V3' : '_APP_OPENSSL_KEY_V3=' . $this->masterKey);
    }

    public function testPreservesLegacyResourceWhenInternalIdsCannotBeResolved(): void
    {
        $migration = new class () extends V25 {
            public function __construct()
            {
            }

            public function migrate(Document $document): Document
            {
                return $this->migrateDocument($document);
            }

            #[\Override]
            protected function resolveInternalIds(string $parentResourceId, string $resourceId, Document $migration): array
            {
                return [];
            }
        };
        $document = new Document([
            '$id' => 'migration',
            '$collection' => 'migrations',
            'resourceId' => 'database:collection',
            'resourceInternalId' => null,
            'resourceType' => Resource::TYPE_DATABASE,
            'parentResourceInternalId' => null,
        ]);

        $result = $migration->migrate($document);

        $this->assertSame('database:collection', $result->getAttribute('resourceId'));
        $this->assertSame(Resource::TYPE_DATABASE, $result->getAttribute('resourceType'));
        $this->assertNull($result->getAttribute('parentResourceId'));
        $this->assertNull($result->getAttribute('parentResourceType'));
        $this->assertNull($result->getAttribute('resourceInternalId'));
        $this->assertNull($result->getAttribute('parentResourceInternalId'));
    }

    /**
     * Monitors and alerts from 2.7 get the severity column with null in it, not its default.
     */
    public function testGivesMonitorsAndAlertsWithoutASeverityWarning(): void
    {
        $migration = new class () extends V25 {
            public function __construct()
            {
            }

            public function migrate(Document $document): Document
            {
                return $this->migrateDocument($document);
            }
        };

        foreach (['monitors', 'monitorAlerts'] as $collection) {
            $missing = $migration->migrate(new Document(['$id' => 'old', '$collection' => $collection, 'severity' => null]));
            $this->assertSame('warning', $missing->getAttribute('severity'), $collection);

            $critical = $migration->migrate(new Document(['$id' => 'set', '$collection' => $collection, 'severity' => 'critical']));
            $this->assertSame('critical', $critical->getAttribute('severity'), $collection);
        }
    }

    public function testRerunResolvesMissingInternalIdsIdempotently(): void
    {
        $migration = new class () extends V25 {
            /**
             * @var array{parentResourceInternalId?: string, resourceInternalId?: string}
             */
            private array $internalIds = [];

            public function __construct()
            {
            }

            public function migrate(Document $document): Document
            {
                return $this->migrateDocument($document);
            }

            /**
             * @param array{parentResourceInternalId?: string, resourceInternalId?: string} $internalIds
             */
            public function setInternalIds(array $internalIds): void
            {
                $this->internalIds = $internalIds;
            }

            /**
             * @return array{parentResourceInternalId?: string, resourceInternalId?: string}
             */
            #[\Override]
            protected function resolveInternalIds(string $parentResourceId, string $resourceId, Document $migration): array
            {
                return $this->internalIds;
            }
        };
        $document = new Document([
            '$id' => 'migration',
            '$collection' => 'migrations',
            'resourceId' => 'database:collection',
            'resourceInternalId' => null,
            'resourceType' => Resource::TYPE_DATABASE,
            'parentResourceInternalId' => null,
        ]);

        $migration->migrate($document);
        $this->assertSame('database:collection', $document->getAttribute('resourceId'));
        $this->assertSame(Resource::TYPE_DATABASE, $document->getAttribute('resourceType'));
        $this->assertNull($document->getAttribute('parentResourceId'));

        $migration->setInternalIds([
            'parentResourceInternalId' => '10',
        ]);
        $migration->migrate($document);
        $this->assertSame('database:collection', $document->getAttribute('resourceId'));
        $this->assertSame(Resource::TYPE_DATABASE, $document->getAttribute('resourceType'));
        $this->assertNull($document->getAttribute('parentResourceId'));

        $migration->setInternalIds([
            'parentResourceInternalId' => '10',
            'resourceInternalId' => '20',
        ]);
        $migration->migrate($document);
        $afterResolution = $document->getArrayCopy();
        $migration->migrate($document);

        $this->assertSame('10', $document->getAttribute('parentResourceInternalId'));
        $this->assertSame('20', $document->getAttribute('resourceInternalId'));
        $this->assertSame('collection', $document->getAttribute('resourceId'));
        $this->assertSame(Resource::TYPE_COLLECTION, $document->getAttribute('resourceType'));
        $this->assertSame('database', $document->getAttribute('parentResourceId'));
        $this->assertSame(Resource::TYPE_DATABASE, $document->getAttribute('parentResourceType'));
        $this->assertSame($afterResolution, $document->getArrayCopy());
    }

    public function testAddsPushBrokerSchemaToProjectFromPreviousRelease(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A project created on 2.2.0 has no pushLedger and no topic sequence, qos or expiry.
        $added = ['sequence', 'qos', 'expiry'];
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if ($id === 'pushLedger' || ($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = $id === 'topics'
                ? \array_filter($collection['attributes'], static fn (Attribute $attribute): bool => !\in_array($attribute->key, $added, true))
                : $collection['attributes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $this->assertInstanceOf(Collection::class, $database->findCollection('pushLedger'));
        $topics = \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $database->getCollection('topics')->getAttribute('attributes', [])
        );
        foreach ($added as $attribute) {
            $this->assertContains($attribute, $topics);
        }
    }

    public function testAddsSessionGeoAndFileFolderToProjectFromPreviousRelease(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A project created on 1.9.x stores no GeoIP record on sessions and no folder on files.
        $geo = [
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
        $collections = Config::getParam('collections', []);
        foreach ($collections['projects'] as $id => $collection) {
            if (($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = $id === 'sessions'
                ? \array_filter($collection['attributes'], static fn (Attribute $attribute): bool => !\in_array($attribute->key, $geo, true))
                : $collection['attributes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $bucket = $authorization->skip(fn () => $database->createDocument('buckets', new Document([
            '$id' => 'bucket',
            'name' => 'Bucket',
            'enabled' => true,
            'maximumFileSize' => 0,
            'allowedFileExtensions' => [],
            'compression' => 'none',
            'encryption' => false,
            'antivirus' => false,
        ])));
        $files = $collections['buckets']['files'];
        $table = 'bucket_' . $bucket->getSequence();
        $database->createCollection(Collection::create(
            id: $table,
            attributes: \array_values(\array_filter($files['attributes'], static fn (Attribute $attribute): bool => $attribute->key !== 'folder')),
            indexes: \array_values(\array_filter($files['indexes'], static fn (Index $index): bool => $index->key !== '_key_folder')),
        ));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $sessions = \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $database->getCollection('sessions')->getAttribute('attributes', [])
        );
        foreach ($geo as $attribute) {
            $this->assertContains($attribute, $sessions);
        }

        $files = $database->getCollection($table);
        $this->assertContains('folder', \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $files->getAttribute('attributes', [])
        ));
        $this->assertContains('_key_folder', \array_map(
            fn (Document $index) => $index->getId(),
            $files->getAttribute('indexes', [])
        ));
    }

    public function testCreatesVideoCollectionsForProjectFromPreviousRelease(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // These collections did not exist on 2.5.0. Seed its schema before running the upgrade.
        $added = ['videos', 'videosTimelines', 'videosRenditions', 'videosRenditionsSegments', 'videosProfiles', 'videosCaptions', 'videosCaptionsSegments', 'videosDrmProviders', 'videosDrmKeys'];
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (\in_array($id, $added, true) || ($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($collection['attributes']),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $authorization->skip(fn () => $database->createDocument('videos', new Document([
            '$id' => 'uploaded-video',
            'bucketId' => 'bucket',
            'fileId' => 'file',
            'name' => 'Preserved upload',
        ])));
        $migration->execute();

        $video = $authorization->skip(fn () => $database->getDocument('videos', 'uploaded-video'));
        $this->assertSame('Preserved upload', $video->getAttribute('name'));
        $this->assertSame('file', $video->getAttribute('fileId'));
        foreach ($added as $collection) {
            $rows = $authorization->skip(fn () => $database->find($collection));
            $this->assertCount($collection === 'videos' ? 1 : 0, $rows);
        }
    }

    public function testCreatesPresenceLogsWithConnectionsForLegacyProject(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A legacy project that never ran V24 has no presenceLogs collection at all.
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if ($id === 'presenceLogs' || ($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($collection['attributes']),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $this->assertInstanceOf(Collection::class, $database->findCollection('presenceLogs'));
        $attributes = \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $database->getCollection('presenceLogs')->getAttribute('attributes', [])
        );
        $this->assertContains('connections', $attributes);
    }

    public function testAddsSizeToExistingRenditionSegments(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A project created before segments stored bytes has the collection without size.
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = $id === 'videosRenditionsSegments'
                ? \array_filter($collection['attributes'], static fn (Attribute $attribute): bool => $attribute->key !== 'size')
                : $collection['attributes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $attributes = \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $database->getCollection('videosRenditionsSegments')->getAttribute('attributes', [])
        );
        $this->assertContains('size', $attributes);
    }

    public function testAddsVideoProtectionToProjectFromPreviousRelease(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        // Empty namespace: this Memory database is dedicated, so encrypt uses the server key.
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('');
        $database->create();

        // A project created on 2.8.2 has videos and renditions with no protection or encryption
        // on them, and neither DRM collection.
        $created = ['videosDrmProviders', 'videosDrmKeys'];
        $added = ['videos' => 'protection', 'videosRenditions' => 'encryption'];
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (\in_array($id, $created, true) || ($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = isset($added[$id])
                ? \array_filter($collection['attributes'], static fn (Attribute $attribute): bool => $attribute->key !== $added[$id])
                : $collection['attributes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $uploaded = $authorization->skip(fn () => $database->createDocument('videos', new Document([
            '$id' => 'uploaded-before',
            'bucketId' => 'bucket',
            'fileId' => 'file',
            'name' => 'Uploaded before the upgrade',
        ])));
        $authorization->skip(fn () => $database->createDocument('videosRenditions', new Document([
            '$id' => 'encoded-before',
            'videoId' => $uploaded->getId(),
            'videoInternalId' => $uploaded->getSequence(),
            'output' => 'cmaf',
            'status' => 'ready',
        ])));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        foreach ($created as $collection) {
            $this->assertInstanceOf(Collection::class, $database->findCollection($collection), $collection);
        }
        foreach ($added as $collection => $attribute) {
            $attributes = \array_map(
                fn (Document $attribute) => $attribute->getId(),
                $database->getCollection($collection)->getAttribute('attributes', [])
            );
            $this->assertContains($attribute, $attributes, $collection);
        }

        $keys = $database->getCollection('videosDrmKeys');
        $keyAttributes = [];
        foreach ($keys->getAttribute('attributes', []) as $attribute) {
            $keyAttributes[$attribute->getId()] = $attribute;
        }
        foreach (['videoId', 'videoInternalId', 'scheme', 'kid', 'value', 'iv'] as $attribute) {
            $this->assertArrayHasKey($attribute, $keyAttributes, $attribute);
        }
        $this->assertContains('encrypt', $keyAttributes['value']->getAttribute('filters', []));
        $schemeIndex = null;
        foreach ($keys->getAttribute('indexes', []) as $index) {
            if ($index->getId() === '_key_video_scheme') {
                $schemeIndex = $index;
                break;
            }
        }
        $this->assertNotNull($schemeIndex);
        $this->assertSame('unique', $schemeIndex->getAttribute('type'));
        $this->assertSame(['videoInternalId', 'scheme'], $schemeIndex->getAttribute('attributes'));

        // What was there before the upgrade is kept, and reads as it is: in the clear.
        $video = $authorization->skip(fn () => $database->getDocument('videos', 'uploaded-before'));
        $this->assertSame('Uploaded before the upgrade', $video->getAttribute('name'));
        $this->assertSame('none', $video->getAttribute('protection', 'none'));
        $rendition = $authorization->skip(fn () => $database->getDocument('videosRenditions', 'encoded-before'));
        $this->assertSame('ready', $rendition->getAttribute('status'));
        $this->assertSame('', $rendition->getAttribute('encryption', ''));

        // A protected video, an encrypted rendition, a provider and a content key can be stored from now on.
        $protected = $authorization->skip(fn () => $database->createDocument('videos', new Document([
            '$id' => 'uploaded-after',
            'bucketId' => 'bucket',
            'fileId' => 'file',
            'name' => 'Uploaded after the upgrade',
            'protection' => 'drm',
        ])));
        $this->assertSame('drm', $protected->getAttribute('protection'));
        $encrypted = $authorization->skip(fn () => $database->createDocument('videosRenditions', new Document([
            '$id' => 'encoded-after',
            'videoId' => $protected->getId(),
            'videoInternalId' => $protected->getSequence(),
            'output' => 'cmaf',
            'status' => 'ready',
            'encryption' => 'cbcs',
        ])));
        $this->assertSame('cbcs', $encrypted->getAttribute('encryption'));
        $provider = $authorization->skip(fn () => $database->createDocument('videosDrmProviders', new Document([
            '$id' => 'axinom',
            'name' => 'Axinom',
            'provider' => 'axinom',
            'enabled' => true,
        ])));
        $this->assertTrue($provider->getAttribute('enabled'));
        $key = $authorization->skip(fn () => $database->createDocument('videosDrmKeys', new Document([
            '$id' => 'cmaf-key',
            'videoId' => $protected->getId(),
            'videoInternalId' => $protected->getSequence(),
            'scheme' => 'cbcs',
            'kid' => '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e',
            'value' => '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c',
            'iv' => 'd58ce954203b7c9a9a9d467f59839249',
        ])));
        $stored = $authorization->skip(fn () => $database->getDocument('videosDrmKeys', $key->getId()));
        $this->assertSame('cbcs', $stored->getAttribute('scheme'));
        $this->assertSame('6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c', $stored->getAttribute('value'));
        // Dedicated database: the column holds the server-key envelope, and a read decrypts it.
        $database->purgeCachedDocument('videosDrmKeys', $key->getId());
        $raw = $authorization->skip(fn () => $database->skipFilters(
            fn () => $database->getDocument('videosDrmKeys', $key->getId()),
            ['encrypt'],
        ))->getAttribute('value');
        $envelope = \json_decode(\is_string($raw) ? $raw : '', true);
        $this->assertIsArray($envelope);
        $this->assertSame(['data', 'method', 'iv', 'tag', 'version'], \array_keys($envelope));
        $this->assertSame('aes-128-gcm', $envelope['method']);
        $this->assertStringNotContainsString('6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c', (string) $raw);
        try {
            $authorization->skip(fn () => $database->createDocument('videosDrmKeys', new Document([
                '$id' => 'cmaf-key-again',
                'videoId' => $protected->getId(),
                'videoInternalId' => $protected->getSequence(),
                'scheme' => 'cbcs',
                'kid' => 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
                'value' => 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
            ])));
            $this->fail('A second cbcs key for the same video must not be stored');
        } catch (Duplicate) {
        }
    }

    public function testAddsReviewPerformanceIndexesToExistingCollections(): void
    {
        $missing = [
            'reviews' => '_key_status_createdAt',
            'reviewFindings' => '_key_reviewInternalId_status',
        ];

        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A project already on 2.7 has the review collections without the performance indexes.
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $indexes = isset($missing[$id])
                ? \array_filter($collection['indexes'], static fn (Index $index): bool => $index->key !== $missing[$id])
                : $collection['indexes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($collection['attributes']),
                indexes: \array_values($indexes),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        foreach ($missing as $collection => $key) {
            $indexes = \array_map(
                fn (Document $index) => $index->getId(),
                $database->getCollection($collection)->getAttribute('indexes', [])
            );
            $this->assertContains($key, $indexes, $collection);
        }
    }

    public function testAddsConnectionsToExistingPresenceLogs(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A project created before this change has presenceLogs but no connections column.
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = $id === 'presenceLogs'
                ? \array_filter($collection['attributes'], static fn (Attribute $attribute): bool => $attribute->key !== 'connections')
                : $collection['attributes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($collection['indexes']),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $attributes = \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $database->getCollection('presenceLogs')->getAttribute('attributes', [])
        );
        $this->assertContains('connections', $attributes);
    }

    public function testBindsExistingPushLedgerToTopicInstances(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A project created on 2.3.0 keys its pushLedger by topic id only.
        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = $collection['attributes'];
            $indexes = $collection['indexes'];
            if ($id === 'pushLedger') {
                $attributes = \array_filter($attributes, static fn (Attribute $attribute): bool => $attribute->key !== 'topicInternalId');
                $indexes = \array_filter($indexes, static fn (Index $index): bool => !\in_array($index->key, ['_key_topicInternalId_sequence', '_key_message_topicInternalId'], true));
                $indexes[] = Index::key(key: '_key_topic_sequence', attributes: ['topic', 'sequence']);
                $indexes[] = Index::unique(key: '_key_message_topic', attributes: ['messageId', 'topic']);
            }
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($indexes),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));
        $authorization->skip(fn () => $database->createDocument('pushLedger', new Document([
            'topic' => 'news',
            'data' => ['body' => 'before upgrade'],
            'messageId' => 'message',
            'sequence' => 1,
        ])));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $ledger = $database->getCollection('pushLedger');
        $attributes = \array_map(fn (Document $attribute) => $attribute->getId(), $ledger->getAttribute('attributes', []));
        $indexes = \array_map(fn (Document $index) => $index->getId(), $ledger->getAttribute('indexes', []));
        $this->assertContains('topicInternalId', $attributes);
        $this->assertContains('_key_topicInternalId_sequence', $indexes);
        $this->assertNotContains('_key_topic_sequence', $indexes, 'replay no longer reads by topic id, so its index must go');
        $this->assertContains('_key_message_topicInternalId', $indexes);
        $this->assertNotContains('_key_message_topic', $indexes, 'deduplication keys on the topic instance, so the topic id unique index must go');

        $published = $authorization->skip(fn () => $database->createDocument('pushLedger', new Document([
            'topic' => 'news',
            'topicInternalId' => '7',
            'data' => ['body' => 'after upgrade'],
            'messageId' => 'message',
            'sequence' => 2,
        ])));
        $this->assertSame('7', $published->getAttribute('topicInternalId'), 'a row written before the upgrade must not block the same message on a topic instance');
    }

    public function testBackfillsLegacyTypeOnExistingTransactions(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        $collections = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id => $collection) {
            if (($collection['$collection'] ?? null) !== Database::METADATA) {
                continue;
            }
            $attributes = $id === 'transactions'
                ? \array_filter($collection['attributes'], static fn (Attribute $attribute): bool => $attribute->key !== 'type')
                : $collection['attributes'];
            $indexes = $id === 'transactions'
                ? \array_filter($collection['indexes'], static fn (Index $index): bool => $index->key !== '_key_type')
                : $collection['indexes'];
            $database->createCollection(Collection::create(
                id: $id,
                attributes: \array_values($attributes),
                indexes: \array_values($indexes),
            ));
        }
        $database->createCollection(Collection::create(id: 'audit'));

        $authorization->skip(fn () => $database->createDocument('transactions', new Document([
            '$id' => 'pre-type-transaction',
            'status' => 'pending',
            'operations' => 1,
            'expiresAt' => DateTime::now(),
        ])));

        $migration = new V25();
        $migration->setProject(new Document(['$id' => 'project', '$sequence' => '1']), $database, $database, $authorization);
        $migration->execute();
        $migration->execute();

        $attributes = \array_map(
            fn (Document $attribute) => $attribute->getId(),
            $database->getCollection('transactions')->getAttribute('attributes', [])
        );
        $this->assertContains('type', $attributes);

        $transaction = $authorization->skip(fn () => $database->getDocument('transactions', 'pre-type-transaction'));
        $this->assertSame(DATABASE_TYPE_LEGACY, $transaction->getAttribute('type'));
    }

    public function testRejectsResourcesCreatedAfterMigration(): void
    {
        $migration = new class () extends V25 {
            public function __construct()
            {
            }

            public function isCandidate(Document $resource, Document $migration): bool
            {
                return $this->predatesMigration($resource, $migration);
            }
        };
        $document = new Document([
            '$createdAt' => '2026-01-02T00:00:00.000+00:00',
        ]);

        $this->assertTrue($migration->isCandidate(new Document([
            '$createdAt' => '2026-01-01T00:00:00.000+00:00',
        ]), $document));
        $this->assertFalse($migration->isCandidate(new Document([
            '$createdAt' => '2026-01-03T00:00:00.000+00:00',
        ]), $document));
        $this->assertFalse($migration->isCandidate(new Document(), $document));
    }

    public function testDropsDevKeysFromConsoleProjects(): void
    {
        $authorization = new Authorization();
        $authorization->disable();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();
        $database->createCollection(Collection::create(
            id: 'projects',
            attributes: [
                Attribute::string(key: 'name', size: 128),
                Attribute::string(key: 'devKeys', size: 16384),
            ],
        ));

        // The console migrates last and gives the platform's projects their keys
        $this->givePlatformKeyCollections($database);
        $migration = new class ($database) extends V25 {
            public function __construct(Database $database)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => [
                    'projects' => ['$collection' => Database::METADATA, '$id' => 'projects', 'attributes' => [
                        Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
                        Attribute::integer(key: 'encryptionCapture', signed: false),
                    ], 'indexes' => []],
                ]];
            }
        };

        \ob_start();
        try {
            $migration->execute();
        } finally {
            \ob_end_clean();
        }

        $this->assertSame(['name', 'encryptionKeyVersion', 'encryptionCapture'], \array_map(
            fn (Attribute $attribute): string => $attribute->key,
            $database->getCollection('projects')->attributes()
        ));
    }

    public function testAnUpgradedConsoleHasTheKeyRotationSchemaOfAFreshInstall(): void
    {
        // CE's own schema, not the merged Config an extending image adds to
        $schema = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console'];
        $collections = \array_intersect_key($schema, \array_flip(['projects', 'projectKeys', 'rotations', 'changelog']));

        // The previous release's projects, without the attributes for keys
        $added = ['encryptionKeyVersion', 'encryptionCapture'];
        $database = $this->platformWithProjects([], withVersion: false);
        $database->deleteCollection('projects');
        $database->createCollection(Collection::create(
            id: 'projects',
            attributes: \array_values(\array_filter(
                $collections['projects']['attributes'],
                static fn (Attribute $attribute): bool => !\in_array($attribute->key, $added, true),
            )),
            indexes: $collections['projects']['indexes'],
        ));
        $migration = new class ($database, $collections) extends V25 {
            public function __construct(Database $database, array $collections)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => $collections];
            }
        };

        // A second run finds everything in place
        \ob_start();
        try {
            $migration->execute();
            $migration->execute();
        } finally {
            \ob_end_clean();
        }

        foreach ($collections as $id => $collection) {
            $database->createCollection(Collection::create(id: 'fresh_' . $id, attributes: $collection['attributes'], indexes: $collection['indexes']));
            $this->assertEquals($database->getCollection('fresh_' . $id)->attributes(), $database->getCollection($id)->attributes(), $id);
            $this->assertEquals($database->getCollection('fresh_' . $id)->indexes(), $database->getCollection($id)->indexes(), $id);
        }
    }

    public function testCreatesProjectKeysForAConsoleFromPreviousRelease(): void
    {
        $authorization = new Authorization();
        $authorization->disable();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // CE's own schema, not the merged Config an extending image adds to

        $schema = (include __DIR__ . '/../../../../app/config/collections.php')['console']['projectKeys'];
        // The console migrates last and gives the platform's projects their keys
        $this->givePlatformKeyCollections($database, keys: false);
        $migration = new class ($database, $schema) extends V25 {
            public function __construct(Database $database, array $schema)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => ['projectKeys' => $schema]];
            }
        };

        \ob_start();
        try {
            $migration->execute();
            $migration->execute();
        } finally {
            \ob_end_clean();
        }

        $projectKeys = $database->getCollection('projectKeys');
        $this->assertSame(
            \array_map(fn (Attribute $attribute): string => $attribute->key, $schema['attributes']),
            \array_map(fn (Attribute $attribute): string => $attribute->key, $projectKeys->attributes())
        );
        $this->assertSame(['_key_project_version'], \array_map(fn (Index $index): string => $index->key, $projectKeys->indexes()));
    }

    public function testReadsTheExpiryOfCertificatesIssuedBeforeTheRelease(): void
    {
        if (!\is_dir(APP_STORAGE_CERTIFICATES) || !\is_writable(APP_STORAGE_CERTIFICATES)) {
            $this->markTestSkipped(APP_STORAGE_CERTIFICATES . ' is not writable.');
        }

        $authorization = new Authorization();
        $authorization->disable();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();

        // A certificates collection from the previous release: no expireDate and no status.
        $certificates = Config::getParam('collections', [])['console']['certificates'];
        $database->createCollection(Collection::create(
            id: 'certificates',
            attributes: \array_values(\array_filter(
                $certificates['attributes'],
                static fn (Attribute $attribute): bool => !\in_array($attribute->key, ['expireDate', 'status'], true)
            )),
            indexes: \array_values($certificates['indexes']),
        ));

        // One certificate is still in storage, the other one is gone.
        $served = \uniqid() . '.v25.test';
        $gone = \uniqid() . '.v25.test';
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        \openssl_x509_export(\openssl_csr_sign(\openssl_csr_new(['commonName' => $served], $key), null, $key, 20), $pem);
        \mkdir(APP_STORAGE_CERTIFICATES . '/' . $served, 0755, true);
        \file_put_contents(APP_STORAGE_CERTIFICATES . '/' . $served . '/cert.pem', $pem);
        foreach ([$served, $gone] as $domain) {
            $database->createDocument('certificates', new Document(['$id' => \md5($domain), 'domain' => $domain, 'attempts' => 5, 'logs' => '']));
        }

        // The console migrates last and gives the platform's projects their keys
        $this->givePlatformKeyCollections($database);
        $migration = new class ($database, $certificates) extends V25 {
            public function __construct(Database $database, array $certificates)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => ['certificates' => $certificates]];
            }
        };

        \ob_start();
        try {
            $migration->execute();
            $migration->execute();
        } finally {
            \ob_end_clean();
            \unlink(APP_STORAGE_CERTIFICATES . '/' . $served . '/cert.pem');
            \rmdir(APP_STORAGE_CERTIFICATES . '/' . $served);
        }

        $expiry = $database->getDocument('certificates', \md5($served))->getAttribute('expireDate');
        $this->assertNotEmpty($expiry);
        $this->assertEqualsWithDelta(\time() + 20 * 24 * 60 * 60, \strtotime($expiry), 120);
        $this->assertEmpty($database->getDocument('certificates', \md5($gone))->getAttribute('expireDate'));
    }

    public function testMovesMonitorsToProjectScopedIds(): void
    {
        $authorization = new Authorization();
        $authorization->disable();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();
        $database->setValidation(false);

        $collections = Config::getParam('collections', [])['console'];
        foreach (['monitors', 'schedules'] as $id) {
            $database->createCollection(Collection::create(
                id: $id,
                // Not a schedule's encrypted data, which would need the project keys of a platform database
                attributes: \array_values(\array_filter(
                    $collections[$id]['attributes'],
                    static fn (Attribute $attribute): bool => !\in_array('encrypt', $attribute->filters, true)
                )),
                indexes: \array_values($collections[$id]['indexes']),
            ));
        }
        // Only the opt-outs: the other user attributes read collections this test has no use for.
        $database->createCollection(Collection::create(
            id: 'users',
            attributes: \array_values(\array_filter(
                $collections['users']['attributes'],
                static fn (Attribute $attribute): bool => $attribute->key === 'alertsUnsubscribed'
            )),
        ));

        // A monitor from the previous release, under its global ID, and the schedule the worker stopped
        // while it could not find the monitor.
        $database->createDocument('monitors', new Document([
            '$id' => 'egress',
            'name' => 'Egress',
            'teamId' => 'team',
            'teamInternalId' => '3',
            'projectId' => 'project',
            'projectInternalId' => '7',
            'region' => 'default',
            'enabled' => true,
        ]));
        $database->createDocument('schedules', new Document([
            '$id' => 'schedule',
            'region' => 'default',
            'resourceType' => SCHEDULE_RESOURCE_TYPE_MONITOR,
            'resourceId' => 'egress',
            'projectId' => 'project',
            'active' => false,
        ]));
        $database->createDocument('users', new Document([
            '$id' => 'user',
            'alertsUnsubscribed' => ['egress', 'type:usage'],
        ]));

        // The console migrates last and gives the platform's projects their keys
        $this->givePlatformKeyCollections($database);
        $migration = new class ($database) extends V25 {
            public function __construct(Database $database)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => []];
            }
        };

        // A second run finds every step done and changes nothing.
        \ob_start();
        try {
            $migration->execute();
            $migration->execute();
        } finally {
            \ob_end_clean();
        }

        $stored = \md5('7:egress');
        $this->assertTrue($database->getDocument('monitors', 'egress')->isEmpty());
        $monitor = $database->getDocument('monitors', $stored);
        $this->assertSame('egress', $monitor->getAttribute('monitorId'));
        $this->assertSame('Egress', $monitor->getAttribute('name'));

        $schedule = $database->getDocument('schedules', 'schedule');
        $this->assertSame($stored, $schedule->getAttribute('resourceId'));
        $this->assertTrue($schedule->getAttribute('active'));

        $this->assertSame([$stored, 'type:usage'], $database->getDocument('users', 'user')->getAttribute('alertsUnsubscribed'));
    }

    public function testMovesEscalationsToOrganizationScopedIds(): void
    {
        $authorization = new Authorization();
        $authorization->disable();
        $database = new Database(new Memory(), new Cache(new NoCache()));
        $database
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();
        $database->setValidation(false);

        $collections = Config::getParam('collections', [])['console'];
        $database->createCollection(Collection::create(
            id: 'escalations',
            attributes: \array_values($collections['escalations']['attributes']),
            indexes: \array_values($collections['escalations']['indexes']),
        ));

        // An escalation from before IDs were scoped, under its global ID, and one created since.
        $database->createDocument('escalations', new Document([
            '$id' => 'on-call',
            'name' => 'On-call',
            'teamId' => 'team',
            'teamInternalId' => '3',
        ]));
        $database->createDocument('escalations', new Document([
            '$id' => Escalations::id('4', 'on-call'),
            'escalationId' => 'on-call',
            'name' => 'Other on-call',
            'teamId' => 'other',
            'teamInternalId' => '4',
        ]));

        // An escalation from before, whose ID its organization took again once IDs were scoped.
        $paged = $database->createDocument('escalations', new Document([
            '$id' => 'paged',
            'name' => 'Paged',
            'teamId' => 'team',
            'teamInternalId' => '3',
            'search' => 'paged Paged',
        ]));
        $database->createDocument('escalations', new Document([
            '$id' => Escalations::id('3', 'paged'),
            'escalationId' => 'paged',
            'name' => 'Paged again',
            'teamId' => 'team',
            'teamInternalId' => '3',
        ]));

        // The console migrates last and gives the platform's projects their keys
        $this->givePlatformKeyCollections($database);
        $migration = new class ($database) extends V25 {
            public function __construct(Database $database)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => []];
            }
        };

        // A second run finds every escalation moved and changes nothing.
        \ob_start();
        try {
            $migration->execute();
            $migration->execute();
        } finally {
            \ob_end_clean();
        }

        $this->assertTrue($database->getDocument('escalations', 'on-call')->isEmpty());
        $moved = $database->getDocument('escalations', \md5('3:on-call'));
        $this->assertSame('on-call', $moved->getAttribute('escalationId'));
        $this->assertSame('On-call', $moved->getAttribute('name'));
        $this->assertSame('Other on-call', $database->getDocument('escalations', \md5('4:on-call'))->getAttribute('name'));

        // Each organization reaches its own escalation by the chosen ID, and only its own.
        $escalations = new Escalations($database);
        $this->assertSame('On-call', $escalations->escalation('on-call', '3')->getAttribute('name'));
        $this->assertSame('Other on-call', $escalations->escalation('on-call', '4')->getAttribute('name'));
        $this->assertTrue($escalations->escalation('on-call', '5')->isEmpty());

        // The colliding one is not hidden: it moves to an ID of its own, and the ID it had stays with the newer one.
        $renamed = 'legacy-' . $paged->getSequence();
        $this->assertTrue($database->getDocument('escalations', 'paged')->isEmpty());
        $this->assertSame('Paged again', $escalations->escalation('paged', '3')->getAttribute('name'));
        $legacy = $escalations->escalation($renamed, '3');
        $this->assertSame('Paged', $legacy->getAttribute('name'));
        $this->assertSame($renamed, $legacy->getAttribute('escalationId'));
        $this->assertSame($paged->getSequence(), $legacy->getSequence());
        $this->assertSame($renamed . ' Paged', $legacy->getAttribute('search'));
    }

    public function testAddsTokensExpireIndex(): void
    {
        $authorization = new Authorization();
        $authorization->disable();

        $database = (new Database(new Memory(), new Cache(new NoCache())))
            ->setDatabase('appwrite')
            ->setNamespace('_project')
            ->setAuthorization($authorization);
        $database->create();

        $collections = Config::getParam('collections', []);
        $tokens = $collections['projects']['tokens'];
        $legacyIndexes = \array_values(\array_filter(
            $tokens['indexes'],
            static fn (Index $index): bool => $index->key !== '_key_expire',
        ));

        $database->createCollection(Collection::create(
            id: 'tokens',
            attributes: $tokens['attributes'],
            indexes: $legacyIndexes,
        ));

        $migration = new class ($database, $tokens) extends V25 {
            /**
             * @param array<string, mixed> $tokens
             */
            public function __construct(Database $database, array $tokens)
            {
                $this->dbForProject = $database;
                $this->project = new Document(['$id' => 'project', '$sequence' => '1']);
                $this->collections = ['projects' => ['tokens' => $tokens]];
            }
        };

        \ob_start();
        try {
            $migration->execute();
            $migration->execute();
        } finally {
            \ob_end_clean();
        }

        $indexKeys = \array_map(
            static fn (Index $index): string => $index->key,
            $database->getCollection('tokens')->indexes(),
        );

        $this->assertContains('_key_expire', $indexKeys);
    }

    public function testGivesTheConsoleThenEachProjectWithoutAKeyItsFirstKey(): void
    {
        $this->withMasterKey(function (): void {
            $database = $this->platformWithProjects(['old' => 0, 'new' => 1], withKeys: true);
            $projectKeys = new Keys($database, new Env());
            $new = $database->getDocument('projects', 'new');
            $projectKeys->create($new, 1);

            $this->migrateConsole($database);

            $console = new Document(['$id' => 'console', '$sequence' => 'console']);
            $old = $database->getDocument('projects', 'old');
            $this->assertSame(32, \strlen($projectKeys->get($console, 1)));
            $this->assertSame(32, \strlen($projectKeys->get($old, 1)));
            $this->assertSame(1, $old->getAttribute('encryptionKeyVersion'));
            $this->assertNull($old->getAttribute('encryptionCapture'), 'no project captures writes until a rotation starts');
            // The console's key is made before any project's
            $this->assertLessThan(
                (int) $database->getDocument('projectKeys', $old->getSequence() . '-1')->getSequence(),
                (int) $database->getDocument('projectKeys', 'console-1')->getSequence(),
            );
            // A project that has its key keeps it, and gets no other
            $this->assertCount(1, $database->find('projectKeys', [Query::equal('projectId', ['new'])]));
        });
    }

    public function testARerunKeepsEveryKeyAndFinishesAnInterruptedRun(): void
    {
        $this->withMasterKey(function (): void {
            // A run stopped after the project's key and before its version
            $database = $this->platformWithProjects(['old' => 0], withKeys: true);
            $projectKeys = new Keys($database, new Env());
            $old = $database->getDocument('projects', 'old');
            $projectKeys->create($old, 1);
            $key = $projectKeys->get($old, 1);

            $this->migrateConsole($database);
            $console = $projectKeys->get(new Document(['$id' => 'console', '$sequence' => 'console']), 1);
            $this->migrateConsole($database);

            $this->assertSame($key, $projectKeys->get($old, 1));
            $this->assertSame($console, $projectKeys->get(new Document(['$id' => 'console', '$sequence' => 'console']), 1));
            $this->assertSame(1, $database->getDocument('projects', 'old')->getAttribute('encryptionKeyVersion'));
            $this->assertSame(2, $database->count('projectKeys'));
        });
    }

    public function testWithoutTheMasterKeyTheMigrationFails(): void
    {
        $database = $this->platformWithProjects(['old' => 0]);

        $this->withMasterKey(function () use ($database): void {
            \putenv('_APP_OPENSSL_KEY_V3');

            try {
                $this->migrateConsole($database);
                $this->fail('A migration without _APP_OPENSSL_KEY_V3 must fail');
            } catch (\RuntimeException $error) {
                $this->assertStringContainsString('_APP_OPENSSL_KEY_V3', $error->getMessage());
            }
        });

        $this->assertSame(0, $database->count('projectKeys'));
        $this->assertSame(0, $database->getDocument('projects', 'old')->getAttribute('encryptionKeyVersion'));
    }

    public function testWithAnotherMasterKeyTheMigrationFailsAndKeepsTheKeys(): void
    {
        $this->withMasterKey(function (): void {
            $database = $this->platformWithProjects(['old' => 0], withKeys: true);
            $console = new Document(['$id' => 'console', '$sequence' => 'console']);
            (new Keys($database, new Env()))->create($console, 1);
            $wrapped = $database->getDocument('projectKeys', 'console-1')->getAttribute('wrappedKey');
            \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

            try {
                $this->migrateConsole($database);
                $this->fail('A key that does not open must fail the migration');
            } catch (\UnexpectedValueException $error) {
                $this->assertSame('Key version 1 of project console exists and does not open.', $error->getMessage());
            }

            $this->assertSame($wrapped, $database->getDocument('projectKeys', 'console-1')->getAttribute('wrappedKey'));
            $this->assertSame(1, $database->count('projectKeys'));
            $this->assertSame(0, $database->getDocument('projects', 'old')->getAttribute('encryptionKeyVersion'));
        });
    }

    public function testAProjectKeyAndItsVersionAreWrittenTogether(): void
    {
        $this->withMasterKey(function (): void {
            // Without the attribute the version write fails, and the key must roll back with it
            $database = $this->platformWithProjects(['old' => 0], withVersion: false);

            try {
                $this->migrateConsole($database, withVersion: false);
                $this->fail('The version write must fail the migration');
            } catch (\Throwable $error) {
                $this->assertNotInstanceOf(\UnexpectedValueException::class, $error);
            }

            $this->assertTrue($database->getDocument('projectKeys', $database->getDocument('projects', 'old')->getSequence() . '-1')->isEmpty());
        });
    }

    /**
     * The platform collections the console's key step reads, for a test about another step: `projects` if it has none,
     * and `projectKeys` unless the migration is to create it.
     */
    private function givePlatformKeyCollections(Database $database, bool $keys = true): void
    {
        try {
            $database->createCollection(Collection::create(id: 'projects', attributes: [
                Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
            ]));
        } catch (Duplicate) {
        }

        if ($keys) {
            $schema = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console']['projectKeys'];
            $database->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));
        }
    }

    /**
     * Runs `$test` with a fresh `_APP_OPENSSL_KEY_V3`, then restores the environment.
     */
    private function withMasterKey(callable $test): void
    {
        $previous = \getenv('_APP_OPENSSL_KEY_V3');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        try {
            $test();
        } finally {
            \putenv($previous === false ? '_APP_OPENSSL_KEY_V3' : '_APP_OPENSSL_KEY_V3=' . $previous);
        }
    }

    /**
     * A platform database from the previous release: projects with their key versions, and projectKeys only with `$withKeys`.
     *
     * @param array<string, int> $projects
     */
    private function platformWithProjects(array $projects, bool $withVersion = true, bool $withKeys = false): Database
    {
        $authorization = new Authorization();
        $authorization->disable();
        $database = (new Database(new Memory(), new Cache(new NoCache())))
            ->setAuthorization($authorization)
            ->setDatabase('migrationTests')
            ->setNamespace('v25_' . \uniqid());
        $database->create();
        $database->createCollection(Collection::create(
            id: 'projects',
            attributes: \array_merge(
                [Attribute::string(key: 'name', size: 128)],
                $withVersion ? [Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false)] : [],
            ),
        ));

        foreach ($projects as $id => $version) {
            $database->createDocument('projects', new Document(\array_merge(
                ['$id' => $id, 'name' => $id],
                $withVersion ? ['encryptionKeyVersion' => $version] : [],
            )));
        }

        // A key made before this migration ran, which only a stack that has the collection can hold
        if ($withKeys) {
            $schema = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console']['projectKeys'];
            $database->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));
        }

        return $database;
    }

    /**
     * Runs V25 for the console, which migrates last, on `$database` as its platform database.
     */
    private function migrateConsole(Database $database, bool $withVersion = true): void
    {
        // CE's own schema, not the merged Config an extending image adds to
        $schema = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console'];
        $collections = ['projectKeys' => $schema['projectKeys']];
        if ($withVersion) {
            $collections['projects'] = ['$collection' => Database::METADATA, '$id' => 'projects', 'attributes' => [
                Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
                Attribute::integer(key: 'encryptionCapture', signed: false),
            ], 'indexes' => []];
        }

        $migration = new class ($database, $collections) extends V25 {
            public function __construct(Database $database, array $collections)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => 'console', '$sequence' => 'console']);
                $this->collections = ['console' => $collections];
            }
        };

        \ob_start();
        try {
            $migration->execute();
        } finally {
            \ob_end_clean();
        }
    }
}
