<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Workers;

use Appwrite\Deployment\Retention;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Publisher\Database as DatabasePublisher;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Execution\Store as ExecutionStore;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Modules\Databases\Workers\Databases as DatabasesWorker;
use Appwrite\Platform\Workers\Deletes;
use Appwrite\Schedule\Source\Functions as FunctionSchedules;
use Executor\Executor;
use PHPUnit\Framework\AssertionFailedError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Appwrite\Messaging\Adapter\Fakes\RecordingPubSub;
use Utopia\Bus\Bus;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Cdn\Certificates\Provider as Certificates;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Lock\Distributed;
use Utopia\Queue\Message;
use Utopia\Queue\Publisher\Synchronous as SynchronousPublisher;
use Utopia\Queue\Queue;
use Utopia\Schedule\Clock\Test as TestClock;
use Utopia\Schedule\Scheduler;
use Utopia\Storage\Device;
use Utopia\Storage\Device\Local;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Telemetry\Adapter\None as NoTelemetry;

require_once __DIR__ . '/../../../../app/init.php';

final class DeletesTest extends TestCase
{
    private Database $database;

    private string|false $key;

    private string $idle;

    protected function setUp(): void
    {
        // Projects default smtp and oAuthProviders through the encrypt filter on every write and read.
        $this->key = \getenv('_APP_OPENSSL_KEY_V1');
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-key');

        // Workers run with authorization disabled, as app/worker.php sets it up.
        $authorization = new Authorization();
        $authorization->disable();

        $this->database = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('_console')
            ->setAuthorization($authorization);

        $this->database->create();

        $collections = Config::getParam('collections', []);
        foreach (['projects' => $collections['console']['projects'], 'schedules' => $collections['console']['schedules'], 'functions' => $collections['projects']['functions']] as $id => $collection) {
            $this->database->createCollection(Collection::create(
                id: $id,
                attributes: $collection['attributes'],
                indexes: $collection['indexes'],
            ));
        }
    }

    protected function tearDown(): void
    {
        \putenv($this->key === false ? '_APP_OPENSSL_KEY_V1' : '_APP_OPENSSL_KEY_V1=' . $this->key);
    }

    private function mqtt(): Mqtt
    {
        return new Mqtt(new NoTelemetry(), new RecordingPubSub());
    }

    public function testQueuedFileCleanupOnlyDeletesTheObsoletePath(): void
    {
        $directory = sys_get_temp_dir() . '/s3-version-' . bin2hex(random_bytes(8));
        mkdir($directory);
        $oldPath = $directory . '/old';
        $currentPath = $directory . '/replacement';
        file_put_contents($oldPath, 'original');
        file_put_contents($currentPath, 'replacement');
        $device = new Local($directory);
        $payload = (new DeleteMessage(type: DELETE_TYPE_FILES, resource: $oldPath))->toArray();
        $message = (new Message())->setPayload($payload);
        try {
            // Queue delivery is at least once; reclaiming an already-removed path is safe.
            for ($attempt = 0; $attempt < 2; $attempt++) {
                (new Deletes())->action(
                    message: $message,
                    project: new Document(['$id' => 'project']),
                    dbForPlatform: $this->database,
                    getProjectDB: fn () => $this->database,
                    getDatabasesDB: fn () => $this->database,
                    deviceForFiles: $device,
                    deviceForFunctions: $device,
                    deviceForSites: $device,
                    deviceForBuilds: $device,
                    deviceForVideos: $device,
                    telemetry: new NoTelemetry(),
                    mqtt: $this->mqtt(),
                    certificates: $this->createStub(Certificates::class),
                    executor: $this->createStub(Executor::class),
                    executionRetention: '',
                    executionsRetentionCount: 0,
                    deploymentRetention: new Retention(),
                    publisherForDeletes: $this->createStub(DeletePublisher::class),
                    publisherForUsage: $this->createStub(UsagePublisher::class),
                    bus: new Bus(),
                    executionStore: $this->createStub(ExecutionStore::class),
                    queueForRealtime: $this->createStub(Realtime::class),
                );
                $this->assertFileDoesNotExist($oldPath);
                $this->assertSame('replacement', file_get_contents($currentPath));
            }
        } finally {
            if (file_exists($oldPath)) {
                unlink($oldPath);
            }
            unlink($currentPath);
            rmdir($directory);
        }
    }

    /**
     * The project row is gone by the time the worker runs, so a message whose
     * document lost its ID must not reach getProjectDB() or the project-ID
     * queries for an empty project, nor build a device rooted at 'app-'.
     */
    public function testProjectDeleteWithoutAnIdTouchesNothing(): void
    {
        $payload = (new DeleteMessage(
            type: DELETE_TYPE_DOCUMENT,
            document: new Document(['$collection' => DELETE_TYPE_PROJECTS, '$sequence' => '7', 'name' => 'nameless']),
        ))->toArray();
        $message = (new Message())->setPayload($payload);

        $dbForPlatform = $this->createMock(Database::class);
        $dbForPlatform->expects($this->never())->method($this->anything());
        $device = $this->createMock(Device::class);
        $device->expects($this->never())->method($this->anything());
        $telemetry = $this->createMock(Telemetry::class);
        $telemetry->expects($this->never())->method('createHistogram');
        $certificates = $this->createMock(Certificates::class);
        $certificates->expects($this->never())->method($this->anything());
        $executionStore = $this->createMock(ExecutionStore::class);
        $executionStore->expects($this->never())->method($this->anything());
        $connections = 0;
        $record = function () use (&$connections): Database {
            $connections++;

            return $this->database;
        };

        $refusal = null;
        try {
            (new Deletes())->action(
                message: $message,
                project: new Document(),
                dbForPlatform: $dbForPlatform,
                getProjectDB: $record,
                getDatabasesDB: $record,
                deviceForFiles: $device,
                deviceForFunctions: $device,
                deviceForSites: $device,
                deviceForBuilds: $device,
                deviceForVideos: $device,
                telemetry: $telemetry,
                mqtt: $this->mqtt(),
                certificates: $certificates,
                executor: $this->createStub(Executor::class),
                executionRetention: '',
                executionsRetentionCount: 0,
                deploymentRetention: new Retention(),
                publisherForDeletes: $this->createStub(DeletePublisher::class),
                publisherForUsage: $this->createStub(UsagePublisher::class),
                bus: new Bus(),
                executionStore: $executionStore,
                queueForRealtime: $this->createStub(Realtime::class),
            );
        } catch (AssertionFailedError $failure) {
            // An unexpected call on a double is the failure under test, not the refusal.
            throw $failure;
        } catch (\Exception $error) {
            $refusal = $error;
        }

        $this->assertSame('Missing project ID', $refusal?->getMessage(), 'a project delete without a project ID must not run');
        $this->assertSame(0, $connections, 'no project or databases connection is opened');
    }

    /**
     * Maintenance jobs can outlive their project: the worker reloads the project by
     * the payload's ID as an empty Document, and getProjectDB() maps an empty
     * project to the platform database, so the project cleanups would run there.
     */
    public function testMaintenanceForDeletedProjectLeavesPlatformDatabaseUntouched(): void
    {
        $collections = Config::getParam('collections', []);
        foreach (['targets', 'sessions', 'tokens', 'challenges', 'transactions', 'transactionLogs', 'presenceLogs', 'sites', 'deployments', 'migrations', 'rules'] as $id) {
            $collection = $collections['console'][$id] ?? $collections['projects'][$id];
            $this->database->createCollection(Collection::create(
                id: $id,
                attributes: $collection['attributes'],
                indexes: $collection['indexes'],
            ));
        }

        $this->database->withPreserveDates(true, fn () => $this->database->skipFilters(fn () => $this->database->createDocument('sessions', new Document([
            '$id' => 'platform-session',
            '$createdAt' => DateTime::format(new \DateTime('-2 years')),
            'userInternalId' => '1',
            'expire' => DateTime::format(new \DateTime('-1 year')),
        ]))));

        $payload = [
            'type' => DELETE_TYPE_MAINTENANCE,
            'project' => ['$id' => 'deleted', '$sequence' => '42'],
        ];
        $message = (new Message())->setPayload($payload);
        $getProjectDB = fn (Document $project): Database => $project->isEmpty()
            ? $this->database
            : throw new \LogicException('No project database for ' . $project->getId());

        (new Deletes())->action(
            message: $message,
            project: new Document(),
            dbForPlatform: $this->database,
            getProjectDB: $getProjectDB,
            getDatabasesDB: $getProjectDB,
            deviceForFiles: $this->createStub(Device::class),
            deviceForFunctions: $this->createStub(Device::class),
            deviceForSites: $this->createStub(Device::class),
            deviceForBuilds: $this->createStub(Device::class),
            deviceForVideos: $this->createStub(Device::class),
            telemetry: new NoTelemetry(),
            mqtt: $this->mqtt(),
            certificates: $this->createStub(Certificates::class),
            executor: $this->createStub(Executor::class),
            executionRetention: DateTime::format(new \DateTime('-14 days')),
            executionsRetentionCount: 0,
            deploymentRetention: new Retention(),
            publisherForDeletes: $this->createStub(DeletePublisher::class),
            publisherForUsage: $this->createStub(UsagePublisher::class),
            bus: new Bus(),
            executionStore: $this->createStub(ExecutionStore::class),
            queueForRealtime: $this->createStub(Realtime::class),
        );

        $session = $this->database->skipFilters(fn () => $this->database->getDocument('sessions', 'platform-session'));
        $this->assertSame('platform-session', $session->getId(), 'the platform database keeps its expired session');
    }

    /**
     * The scheduler keeps every schedule in memory and syncs from the rows whose
     * resourceUpdatedAt moved since its last read. A row removed outright never
     * moves, so a deleted project's functions kept firing every minute until
     * the next full snapshot, into a worker that could no longer find the
     * project. Deleting the project has to reach the scheduler on its next
     * incremental sync.
     */
    public function testDeletedProjectSchedulesStopFiringOnTheNextSync(): void
    {
        $this->addSchedule('deleted', 'cleanup');
        $this->addSchedule('deleted', 'report');
        $this->addSchedule('kept', 'digest');

        $clock = new TestClock(new \DateTimeImmutable('-1 minute', new \DateTimeZone('UTC')));
        $scheduler = new Scheduler(
            source: new FunctionSchedules(
                $this->database,
                fn (Document $project): Database => $this->database,
                fn (): bool => false,
                fn (array $schedule): int => 0,
            ),
            clock: $clock,
        );

        $scheduler->reconcile(full: true);
        $this->assertSame(3, $scheduler->count());

        // The API removes the project, then the deletes worker cleans up after it.
        $this->database->skipFilters(fn () => $this->database->deleteDocument('projects', 'deleted'));
        (new TestDeletes())->stopSchedules($this->database, 'deleted');

        $clock->advance(10);
        $scheduler->reconcile();

        $this->assertSame(1, $scheduler->count(), 'only the schedule of the project that still exists may fire');
    }

    public function testIdleUploadKeepsItsRowUntilTheAbortRetriesRunOut(): void
    {
        $collection = $this->createIdleUploads(['failing' => [], 'missing' => []]);

        $device = $this->createMock(Device::class);
        $device->method('abort')->willReturnCallback(fn (string $path, string $uploadId): bool => $uploadId === 'missing'
            ? throw new \Utopia\Storage\Exception\NotFoundException()
            : throw new \Exception('Abort failed'));
        $device->expects($this->once())->method('delete')->with('/uploads/failing', true);

        $this->runMaintenance($device);
        $this->assertTrue($this->database->getDocument($collection, 'missing')->isEmpty(), 'an upload the device no longer has is removed at once');

        $this->runMaintenance($device);
        $failing = $this->database->getDocument($collection, 'failing');
        $this->assertSame(2, $failing->getAttribute('metadata')['abortAttempts']);
        $this->assertSame('failing', $failing->getAttribute('metadata')['uploadId'], 'the upload ID is kept for the next attempt');
        $this->assertSame(\strtotime($this->idle), \strtotime($failing->getUpdatedAt()), 'a failed attempt leaves the row idle');

        $this->runMaintenance($device);
        $this->assertTrue($this->database->getDocument($collection, 'failing')->isEmpty(), 'the last attempt removes the row');
    }

    public function testUploadCleanupStopsOnceItsLeaseIsLost(): void
    {
        if (!\class_exists(\Redis::class)) {
            $this->markTestSkipped('The redis extension is required');
        }

        $collection = $this->createIdleUploads(['failing' => ['abortAttempts' => 2]]);

        $device = $this->createMock(Device::class);
        $device->expects($this->once())->method('abort')->willThrowException(new \Exception('Abort failed'));
        $device->expects($this->never())->method('delete');

        // The lease is held for the abort and lapses before the fallback delete.
        $redis = $this->createStub(\Redis::class);
        $redis->method('eval')->willReturnOnConsecutiveCalls(1, 0);
        $lock = (new Distributed($redis, 'upload'))->adopt('token');

        $this->runMaintenance($device, fn (string $key, int $ttl, callable $callback) => $callback($lock));

        $this->assertFalse($this->database->getDocument($collection, 'failing')->isEmpty(), 'a resumed upload keeps its row and bytes');
    }

    /**
     * @param array<string, array<string, mixed>> $uploads file ID => extra metadata
     */
    private function createIdleUploads(array $uploads): string
    {
        $collections = Config::getParam('collections', []);
        foreach (['targets', 'sessions', 'tokens', 'challenges', 'transactions', 'transactionLogs', 'presenceLogs', 'pushLedger', 'sites', 'deployments', 'migrations', 'rules', 'videosRenditions', 'videosCaptions', 'reviews'] as $id) {
            $schema = $collections['console'][$id] ?? $collections['projects'][$id];
            $this->database->createCollection(Collection::create(id: $id, attributes: $schema['attributes'], indexes: $schema['indexes']));
        }
        $buckets = $collections['projects']['buckets'];
        $this->database->createCollection(Collection::create(id: 'buckets', attributes: $buckets['attributes'], indexes: $buckets['indexes']));
        $bucket = $this->database->createDocument('buckets', new Document([
            '$id' => 'uploads',
            'name' => 'Uploads',
            'enabled' => true,
            'maximumFileSize' => 0,
            'allowedFileExtensions' => [],
            'compression' => 'none',
            'encryption' => false,
            'antivirus' => false,
        ]));
        $files = $collections['buckets']['files'];
        $collection = 'bucket_' . $bucket->getSequence();
        $this->database->createCollection(Collection::create(id: $collection, attributes: $files['attributes'], indexes: $files['indexes']));

        $this->idle = DateTime::format(new \DateTime('-8 days'));
        foreach ($uploads as $fileId => $metadata) {
            $this->database->withPreserveDates(true, fn () => $this->database->createDocument($collection, new Document([
                '$id' => $fileId,
                '$updatedAt' => $this->idle,
                'bucketId' => 'uploads',
                'bucketInternalId' => $bucket->getSequence(),
                'name' => $fileId,
                'path' => '/uploads/' . $fileId,
                'signature' => '',
                'chunksTotal' => 2,
                'chunksUploaded' => 1,
                'metadata' => ['uploadId' => $fileId, ...$metadata],
            ])));
        }

        return $collection;
    }

    /**
     * Retention deletes a deployment's row and queues its cleanup, without the delete endpoints.
     *
     * @param array<string, string> $attributes
     */
    #[DataProvider('provideDeployedResources')]
    public function testDeletedDeploymentIsNoLongerTheLatest(string $collection, array $attributes): void
    {
        $schemas = Config::getParam('collections', []);
        foreach ([
            'sites' => $schemas['projects']['sites'],
            'deployments' => $schemas['projects']['deployments'],
            'variables' => $schemas['projects']['variables'],
            'rules' => $schemas['console']['rules'],
        ] as $id => $schema) {
            $this->database->createCollection(Collection::create(
                id: $id,
                attributes: $schema['attributes'],
                indexes: $schema['indexes'],
            ));
        }

        $this->database->skipFilters(function () use ($collection, $attributes): void {
            $resource = $this->database->createDocument($collection, new Document([
                '$id' => 'resource',
                'name' => 'resource',
                ...$attributes,
                'enabled' => true,
                'live' => true,
                'logging' => true,
                'deploymentId' => 'active',
            ]));

            foreach (['active', 'preview', 'newest'] as $index => $id) {
                $deployment = $this->database->createDocument('deployments', new Document([
                    '$id' => $id,
                    '$createdAt' => "2026-09-1{$index}T00:00:00.000+00:00",
                    'resourceId' => $resource->getId(),
                    'resourceInternalId' => $resource->getSequence(),
                    'resourceType' => $collection,
                    'type' => 'manual',
                    'status' => 'ready',
                ]));
            }

            $this->database->updateDocument($collection, 'resource', new Document([
                'latestDeploymentId' => $deployment->getId(),
                'latestDeploymentInternalId' => $deployment->getSequence(),
                'latestDeploymentCreatedAt' => $deployment->getCreatedAt(),
                'latestDeploymentStatus' => 'building',
            ]));
        });

        // An older deployment leaves the latest one in place
        $this->deleteDeployment('preview');
        $this->assertSame('newest', $this->database->getDocument($collection, 'resource')->getAttribute('latestDeploymentId'));

        // A parallel deletion left the latest one on a deployment that is gone too
        $this->database->skipFilters(fn () => $this->database->updateDocument($collection, 'resource', new Document(['latestDeploymentId' => 'preview'])));

        $active = $this->database->getDocument('deployments', 'active');
        $this->deleteDeployment('newest');
        $resource = $this->database->getDocument($collection, 'resource');
        $this->assertSame('active', $resource->getAttribute('latestDeploymentId'));
        $this->assertSame($active->getSequence(), $resource->getAttribute('latestDeploymentInternalId'));
        $this->assertSame($active->getCreatedAt(), $resource->getAttribute('latestDeploymentCreatedAt'));
        $this->assertSame('ready', $resource->getAttribute('latestDeploymentStatus'));

        $this->deleteDeployment('active');
        $resource = $this->database->getDocument($collection, 'resource');
        $this->assertSame('', $resource->getAttribute('latestDeploymentId'));
        $this->assertSame('', $resource->getAttribute('latestDeploymentInternalId'));
        $this->assertNull($resource->getAttribute('latestDeploymentCreatedAt'));
        $this->assertSame('', $resource->getAttribute('latestDeploymentStatus'));
    }

    /**
     * @return \Iterator<string, array{string, array<string, string>}>
     */
    public static function provideDeployedResources(): \Iterator
    {
        yield 'site' => ['sites', ['framework' => 'other', 'buildRuntime' => 'node-22']];
        yield 'function' => ['functions', ['runtime' => 'node-22']];
    }

    private function deleteDeployment(string $deploymentId): void
    {
        $deployment = $this->database->getDocument('deployments', $deploymentId);
        $this->database->deleteDocument('deployments', $deploymentId);

        $device = $this->createStub(Device::class);
        (new Deletes())->action(
            message: (new Message())->setPayload((new DeleteMessage(
                type: DELETE_TYPE_DOCUMENT,
                document: $deployment,
            ))->toArray()),
            project: new Document(['$id' => 'project', '$sequence' => '1']),
            dbForPlatform: $this->database,
            getProjectDB: fn () => $this->database,
            getDatabasesDB: fn () => $this->database,
            deviceForFiles: $device,
            deviceForFunctions: $device,
            deviceForSites: $device,
            deviceForBuilds: $device,
            deviceForVideos: $device,
            telemetry: new NoTelemetry(),
            mqtt: $this->mqtt(),
            certificates: $this->createStub(Certificates::class),
            executor: $this->createStub(Executor::class),
            executionRetention: '',
            executionsRetentionCount: 0,
            deploymentRetention: new Retention(),
            publisherForDeletes: $this->createStub(DeletePublisher::class),
            publisherForUsage: $this->createStub(UsagePublisher::class),
            bus: new Bus(),
            executionStore: $this->createStub(ExecutionStore::class),
            queueForRealtime: $this->createStub(Realtime::class),
        );
    }

    private function runMaintenance(Device $deviceForFiles, ?callable $locks = null): void
    {
        $project = new Document(['$id' => 'project', '$sequence' => '1']);
        (new Deletes())->action(
            message: (new Message())->setPayload([
                'type' => DELETE_TYPE_MAINTENANCE,
                'project' => ['$id' => $project->getId(), '$sequence' => $project->getSequence()],
            ]),
            project: $project,
            dbForPlatform: $this->database,
            getProjectDB: fn () => $this->database,
            getDatabasesDB: fn () => $this->database,
            deviceForFiles: $deviceForFiles,
            deviceForFunctions: $this->createStub(Device::class),
            deviceForSites: $this->createStub(Device::class),
            deviceForBuilds: $this->createStub(Device::class),
            deviceForVideos: $this->createStub(Device::class),
            telemetry: new NoTelemetry(),
            mqtt: $this->mqtt(),
            certificates: $this->createStub(Certificates::class),
            executor: $this->createStub(Executor::class),
            executionRetention: DateTime::format(new \DateTime('-14 days')),
            executionsRetentionCount: 0,
            deploymentRetention: new Retention(),
            publisherForDeletes: $this->createStub(DeletePublisher::class),
            publisherForUsage: $this->createStub(UsagePublisher::class),
            bus: new Bus(),
            executionStore: $this->createStub(ExecutionStore::class),
            queueForRealtime: $this->createStub(Realtime::class),
            locks: $locks,
        );
    }

    private function addSchedule(string $projectId, string $functionId): void
    {
        // Projects and functions carry subquery filters into collections this
        // test has no use for; the schedule source reads them unfiltered too.
        $this->database->skipFilters(function () use ($projectId, $functionId): void {
            if ($this->database->getDocument('projects', $projectId)->isEmpty()) {
                $this->database->createDocument('projects', new Document([
                    '$id' => $projectId,
                    'name' => $projectId,
                    'region' => System::getEnv('_APP_REGION', 'default'),
                    'teamInternalId' => '1',
                    'database' => 'memory',
                ]));
            }

            $this->database->createDocument('functions', new Document([
                '$id' => $functionId,
                'name' => $functionId,
                'runtime' => 'node-22',
                'schedule' => '* * * * *',
                'enabled' => true,
                'live' => true,
                'logging' => true,
            ]));
        });

        $this->database->createDocument('schedules', new Document([
            'region' => System::getEnv('_APP_REGION', 'default'),
            'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION,
            'resourceId' => $functionId,
            'resourceInternalId' => '1',
            'resourceUpdatedAt' => DateTime::addSeconds(new \DateTime(), -3600),
            'projectId' => $projectId,
            'projectInternalId' => '1',
            'schedule' => '* * * * *',
            'active' => true,
        ]));
    }

    public function testMaintenanceEnqueuesExpiredSoftDeletedCollections(): void
    {
        $seeded = $this->seedSoftDeleteDatabases();
        $published = [];

        $this->runMaintenanceWithDatabasePublisher($this->recordingDatabasePublisher($published));

        $this->assertCount(1, $published);
        $this->assertSame(DATABASE_TYPE_DELETE_COLLECTION, $published[0]['type']);
        $this->assertSame('db1', $published[0]['database']['$id']);
        $this->assertSame('expired', $published[0]['table']['$id']);
        $this->assertSame($seeded['expired']->getSequence(), $published[0]['table']['$sequence']);
    }

    public function testMaintenanceAndDatabasesWorkerEndToEndPurgeOfExpiredCollection(): void
    {
        $seeded = $this->seedSoftDeleteDatabases(withPhysicalCollections: true);
        $databaseTable = $seeded['databaseTable'];
        $active = $seeded['active'];
        $recent = $seeded['recent'];
        $expired = $seeded['expired'];

        $published = [];
        $this->runMaintenanceWithDatabasePublisher($this->recordingDatabasePublisher($published));

        $this->assertCount(1, $published);

        (new DatabasesWorker())->action(
            message: (new Message([
                'pid' => 'pid',
                'queue' => 'v1-databases',
                'timestamp' => \time(),
                'payload' => $published[0],
            ])),
            project: new Document(['$id' => 'project', '$sequence' => '1']),
            dbForPlatform: $this->database,
            dbForProject: $this->database,
            getDatabasesDB: fn () => $this->database,
            queueForRealtime: $this->createStub(Realtime::class),
        );

        $this->assertTrue($this->database->getDocument($databaseTable, 'expired')->isEmpty());
        $this->assertNull($this->database->findCollection($databaseTable . '_collection_' . $expired->getSequence()));

        $this->assertFalse($this->database->getDocument($databaseTable, 'active')->isEmpty());
        $this->assertInstanceOf(Collection::class, $this->database->findCollection($databaseTable . '_collection_' . $active->getSequence()));
        $this->assertFalse($this->database->getDocument($databaseTable, 'recent')->isEmpty());
        $this->assertInstanceOf(Collection::class, $this->database->findCollection($databaseTable . '_collection_' . $recent->getSequence()));
    }

    /**
     * @return array{databaseTable: string, active: Document, recent: Document, expired: Document}
     */
    private function seedSoftDeleteDatabases(bool $withPhysicalCollections = false): array
    {
        $collections = Config::getParam('collections', []);
        foreach (['targets', 'sessions', 'tokens', 'challenges', 'transactions', 'transactionLogs', 'presenceLogs', 'pushLedger', 'sites', 'deployments', 'migrations', 'rules', 'videosRenditions', 'videosCaptions', 'reviews', 'buckets', 'databases', 'attributes', 'indexes'] as $id) {
            $schema = $collections['console'][$id] ?? $collections['projects'][$id];
            $this->database->createCollection(Collection::create(id: $id, attributes: $schema['attributes'], indexes: $schema['indexes']));
        }

        $databaseDoc = $this->database->createDocument('databases', new Document([
            '$id' => 'db1',
            'name' => 'DB 1',
            'enabled' => true,
        ]));

        $databaseTable = 'database_' . $databaseDoc->getSequence();
        $collectionsSchema = $collections['databases']['collections'];
        $this->database->createCollection(Collection::create(
            id: $databaseTable,
            attributes: $collectionsSchema['attributes'],
            indexes: $collectionsSchema['indexes'],
        ));

        $active = $this->database->createDocument($databaseTable, new Document([
            '$id' => 'active',
            'databaseInternalId' => (string) $databaseDoc->getSequence(),
            'databaseId' => $databaseDoc->getId(),
            'name' => 'Active',
            'enabled' => true,
            'documentSecurity' => false,
            'deletedAt' => null,
        ]));
        $recent = $this->database->createDocument($databaseTable, new Document([
            '$id' => 'recent',
            'databaseInternalId' => (string) $databaseDoc->getSequence(),
            'databaseId' => $databaseDoc->getId(),
            'name' => 'Recent',
            'enabled' => true,
            'documentSecurity' => false,
            'deletedAt' => DateTime::format(new \DateTime('-60 seconds')),
        ]));
        $expired = $this->database->createDocument($databaseTable, new Document([
            '$id' => 'expired',
            'databaseInternalId' => (string) $databaseDoc->getSequence(),
            'databaseId' => $databaseDoc->getId(),
            'name' => 'Expired',
            'enabled' => true,
            'documentSecurity' => false,
            'deletedAt' => DateTime::format(new \DateTime('-600 seconds')),
        ]));

        if ($withPhysicalCollections) {
            foreach ([$active, $recent, $expired] as $collection) {
                $this->database->createCollection(Collection::create(
                    id: $databaseTable . '_collection_' . $collection->getSequence(),
                ));
            }
        }

        return [
            'databaseTable' => $databaseTable,
            'active' => $active,
            'recent' => $recent,
            'expired' => $expired,
        ];
    }

    /**
     * @param list<array<string, mixed>> $published
     */
    private function recordingDatabasePublisher(array &$published): DatabasePublisher
    {
        $recorder = new class ($published) implements SynchronousPublisher {
            /**
             * @param list<array<string, mixed>> $published
             */
            public function __construct(public array &$published)
            {
            }

            public function publish(Queue $queue, array $payload): bool
            {
                $this->published[] = $payload;
                return true;
            }

            public function publishMany(Queue $queue, array $payloads): bool
            {
                foreach ($payloads as $payload) {
                    $this->published[] = $payload;
                }
                return true;
            }

            public function retry(Queue $queue, ?int $limit = null): void
            {
            }

            public function getQueueSize(Queue $queue, bool $failedJobs = false): int
            {
                return 0;
            }

            public function getQueueAge(Queue $queue): int
            {
                return 0;
            }

            public function getFailedCount(Queue $queue): int
            {
                return 0;
            }
        };

        return new DatabasePublisher($recorder, new Queue(Event::DATABASE_QUEUE_NAME));
    }

    private function runMaintenanceWithDatabasePublisher(DatabasePublisher $publisher): void
    {
        $previous = \getenv('_APP_DATABASE_DELETE_GRACE_PERIOD');
        \putenv('_APP_DATABASE_DELETE_GRACE_PERIOD=300');

        try {
            $project = new Document(['$id' => 'project', '$sequence' => '1']);
            (new Deletes())->action(
                message: (new Message())->setPayload([
                    'type' => DELETE_TYPE_MAINTENANCE,
                    'project' => ['$id' => $project->getId(), '$sequence' => $project->getSequence()],
                ]),
                project: $project,
                dbForPlatform: $this->database,
                getProjectDB: fn () => $this->database,
                getDatabasesDB: fn () => $this->database,
                deviceForFiles: $this->createStub(Device::class),
                deviceForFunctions: $this->createStub(Device::class),
                deviceForSites: $this->createStub(Device::class),
                deviceForBuilds: $this->createStub(Device::class),
                deviceForVideos: $this->createStub(Device::class),
                telemetry: new NoTelemetry(),
                mqtt: $this->mqtt(),
                certificates: $this->createStub(Certificates::class),
                executor: $this->createStub(Executor::class),
                executionRetention: DateTime::format(new \DateTime('-14 days')),
                executionsRetentionCount: 0,
                deploymentRetention: new Retention(),
                publisherForDeletes: $this->createStub(DeletePublisher::class),
                publisherForUsage: $this->createStub(UsagePublisher::class),
                bus: new Bus(),
                executionStore: $this->createStub(ExecutionStore::class),
                queueForRealtime: $this->createStub(Realtime::class),
                publisherForDatabase: $publisher,
            );
        } finally {
            \putenv($previous === false ? '_APP_DATABASE_DELETE_GRACE_PERIOD' : '_APP_DATABASE_DELETE_GRACE_PERIOD=' . $previous);
        }
    }
}

final class TestDeletes extends Deletes
{
    public function stopSchedules(Database $dbForPlatform, string $projectId): void
    {
        $this->deactivateSchedules($dbForPlatform, $projectId);
    }
}
