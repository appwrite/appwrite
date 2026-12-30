<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Workers;

use Appwrite\Alert\Escalations;
use Appwrite\Database\Factory;
use Appwrite\Deployment\Retention;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Execution\Store as ExecutionStore;
use Appwrite\Locking\Locks;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Workers\Deletes;
use Appwrite\Schedule\Source\Functions as FunctionSchedules;
use Executor\Executor;
use PHPUnit\Framework\AssertionFailedError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Appwrite\Messaging\Adapter\Fakes\RecordingPubSub;
use Tests\Unit\Locking\FakeLocks;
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
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\DI\Container;
use Utopia\Lock\Distributed;
use Utopia\Pools\Group;
use Utopia\Queue\Message;
use Utopia\Registry\Registry;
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

    private string|false $masterKey;

    private mixed $register;

    private Keys $projectKeys;

    protected function setUp(): void
    {
        // Projects default smtp and oAuthProviders through the encrypt filter on every write and read.
        $this->key = \getenv('_APP_OPENSSL_KEY_V1');
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-key');
        // Project keys are wrapped under this one.
        $this->masterKey = \getenv('_APP_OPENSSL_KEY_V3');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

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

        // CE's own collections: an image that extends this config adds collections these tests never create
        $schema = (include __DIR__ . '/../../../../app/config/collections.php')['console']['projectKeys'];
        $this->database->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));
        $this->projectKeys = new Keys($this->database, new Env());

        // The encrypt filter finds the platform database here
        $factory = $this->createStub(Factory::class);
        $factory->method('platform')->willReturn($this->database);
        $register = new Registry();
        $register->set('pools', static fn (): Group => new Group());
        $register->set('cache', static fn (): Cache => new Cache(new MemoryCache()));
        $register->set('databaseFactory', static fn (): \Closure => static fn (): Factory => $factory);
        $this->register = $GLOBALS['register'] ?? null;
        $GLOBALS['register'] = $register;
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;
        \putenv($this->masterKey === false ? '_APP_OPENSSL_KEY_V3' : '_APP_OPENSSL_KEY_V3=' . $this->masterKey);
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

    public function testADeletedProjectsSchedulesStopAndAreSwept(): void
    {
        $this->addSealedSchedule('deleted', 'function', ['path' => '/run']);
        $this->addSealedSchedule('deleted', 'empty', []);
        $this->addSealedSchedule('deleted', 'backup', ['retention' => 7], ['resourceType' => 'backup', 'projectInternalId' => null]);
        $this->addSealedSchedule('kept', 'kept', ['path' => '/run']);
        $stored = $this->storedSchedules();
        $project = new Document(['$id' => 'deleted', '$sequence' => $this->sequence('deleted')]);

        // The API removes the project, then the deletes worker cleans up after it
        $this->database->skipFilters(fn () => $this->database->deleteDocument('projects', 'deleted'));
        $this->deleteProject($project);

        $this->assertCount(1, $this->database->find('projectKeys'), 'the key goes with its project');
        $stopped = $this->storedSchedules();
        $this->assertSame(
            ['function' => false, 'empty' => false, 'backup' => false, 'kept' => true],
            \array_map(static fn (Document $schedule): bool => $schedule->getAttribute('active'), $stopped),
        );
        foreach ($stored as $id => $schedule) {
            $this->assertSame($schedule->getAttribute('data'), $stopped[$id]->getAttribute('data'), $id);
        }

        $this->work(new DeleteMessage(type: DELETE_TYPE_SCHEDULES, datetime: DateTime::addSeconds(new \DateTime(), 60)), $this->database, $this->database);

        $this->assertSame(['kept'], \array_keys($this->storedSchedules()), 'the sweep removes rows it cannot decrypt');
        $this->assertSame(['path' => '/run'], $this->database->getDocument('schedules', 'kept')->getAttribute('data'));
    }

    public function testAScheduleLeftByADeletedProjectDoesNotStopTheOthers(): void
    {
        $this->addSealedSchedule('deleted', 'left', ['path' => '/run']);
        $this->addSealedSchedule('kept', 'kept', ['path' => '/run']);
        $this->dropProject('deleted');

        $errors = [];
        $scheduler = new Scheduler(
            source: new FunctionSchedules(
                $this->database,
                fn (Document $project): Database => $this->database,
                fn (): bool => false,
                fn (array $schedule): int => 0,
            ),
            onError: function (\Throwable $error) use (&$errors): void {
                $errors[] = $error->getMessage();
            },
        );
        $scheduler->reconcile(full: true);

        $this->assertSame(1, $scheduler->count());
        $this->assertSame(['Project not found: deleted'], $errors);
        $this->assertSame(['kept'], \array_keys($this->storedSchedules()));
    }

    public function testAnEscalationOfADeletedProjectIsForgotten(): void
    {
        $this->addSealedSchedule('deleted', 'alert', ['path' => '/run'], ['resourceType' => SCHEDULE_RESOURCE_TYPE_ESCALATION]);
        $stored = $this->storedSchedules()['alert'];
        $this->dropProject('deleted');

        new Escalations($this->database)->forget('alert');

        $forgotten = $this->storedSchedules()['alert'];
        $this->assertFalse($forgotten->getAttribute('active'));
        $this->assertSame($stored->getAttribute('data'), $forgotten->getAttribute('data'));
    }

    public function testDeletingAnOrganizationDeletesProjectsWhoseSettingsAreSealed(): void
    {
        $this->addSealedProjects();

        $this->workWithQueued($this->organization());

        $this->assertSame(['kept'], $this->projectIds());
        $this->assertSame(['kept'], $this->keyOwners());
    }

    public function testAJobOfAProjectWhoseKeysAreGoneFindsNoProject(): void
    {
        $this->addSealedProjects();
        $job = new DeleteMessage(
            project: new Document(['$id' => 'first', '$sequence' => $this->sequence('first')]),
            type: DELETE_TYPE_DOCUMENT,
        );
        $this->assertSame(['password' => 'secret'], $this->loadProject($job)->getAttribute('smtp'));

        // The execution store goes after the keys, so a job of the project that starts then runs without them
        $owners = [];
        $loaded = [];
        $executionStore = $this->createStub(ExecutionStore::class);
        $executionStore->method('deleteProject')->willReturnCallback(function (string $projectId) use ($job, &$owners, &$loaded): void {
            if ($projectId === 'first') {
                $owners = $this->keyOwners();
                $loaded[] = $this->loadProject($job)->getId();
            }
        });

        $this->workWithQueued($this->organization(), $executionStore);

        $this->assertNotContains('first', $owners);
        $this->assertSame([''], $loaded);
        $this->assertSame(['kept'], $this->keyOwners());
    }

    public function testAProjectsJobRemovesARowThatIsStillThereBeforeTheKeys(): void
    {
        $this->addSealedProjects();
        $project = $this->database->skipFilters(fn (): Document => $this->database->getDocument('projects', 'first'), [...APP_PROJECTS_SUBQUERIES, 'encrypt']);
        $job = new DeleteMessage(project: $project, type: DELETE_TYPE_DOCUMENT, document: $project);

        $loaded = [];
        $executionStore = $this->createStub(ExecutionStore::class);
        $executionStore->method('deleteProject')->willReturnCallback(function () use ($job, &$loaded): void {
            $loaded[] = $this->loadProject($job)->getId();
        });

        $this->work($job, $this->database, $this->projectDatabase('1'), $executionStore);

        $this->assertSame([''], $loaded);
        $this->assertSame(['second', 'kept'], $this->projectIds());
        $this->assertSame(['second', 'kept'], $this->keyOwners());
    }

    public function testAJobOfALiveProjectWithoutItsKeyFails(): void
    {
        $this->addSealedProjects();
        $sequence = $this->sequence('first');
        $this->database->deleteDocuments('projectKeys', [Query::equal('projectId', ['first'])]);

        $this->expectExceptionMessage("Project key {$sequence}-1 not found.");

        $this->loadProject(new DeleteMessage(project: new Document(['$id' => 'first', '$sequence' => $sequence])));
    }

    public function testAProjectDeleteOfAnOrganizationThatFailsIsFinishedByItsRetry(): void
    {
        $this->addSealedProjects();
        $jobs = $this->work($this->organization(), $this->database, $this->projectDatabase('1'));
        $this->assertSame(['first', 'second'], \array_map(static fn (DeleteMessage $job): string => (string) $job->document?->getId(), $jobs));
        $this->assertSame(['kept'], $this->projectIds());
        $this->assertSame(['first', 'second', 'kept'], $this->keyOwners(), 'the keys go with the project\'s own job');

        $failing = (new KeyDeleteFailingDatabase($this->database->getAdapter(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('_console')
            ->setAuthorization($this->database->getAuthorization());
        $failure = null;
        try {
            $this->work($jobs[0], $failing, $this->projectDatabase('1'));
        } catch (\RuntimeException $error) {
            $failure = $error->getMessage();
        }
        $this->assertSame('Project key delete timed out', $failure);

        foreach ($jobs as $job) {
            $this->work($job, $this->database, $this->projectDatabase('1'));
        }

        $this->assertSame(['kept'], $this->keyOwners());
    }

    public function testAKeyCreatedWhileAnOrganizationIsDeletedDoesNotStay(): void
    {
        // Made before project keys, so a migration that runs meanwhile gives it its first key
        $this->database->skipFilters(fn (): Document => $this->database->createDocument('projects', new Document([
            '$id' => 'old',
            'name' => 'old',
            'region' => System::getEnv('_APP_REGION', 'default'),
            'teamInternalId' => '1',
            'database' => 'memory',
        ])));

        $jobs = [];
        $publisher = $this->createStub(DeletePublisher::class);
        $publisher->method('enqueue')->willReturnCallback(function (DeleteMessage $job) use (&$jobs): bool {
            $jobs[] = $job;
            $this->migrateKey('old');

            return true;
        });
        // Called right after the project's keys are deleted
        $executionStore = $this->createStub(ExecutionStore::class);
        $executionStore->method('deleteProject')->willReturnCallback(fn () => $this->migrateKey('old'));

        $this->work($this->organization(), $this->database, $this->projectDatabase('1'), $executionStore, $publisher);
        foreach ($jobs as $job) {
            $this->work($job, $this->database, $this->projectDatabase('1'), $executionStore);
        }

        $this->assertSame([], $this->projectIds());
        $this->assertSame([], $this->keyOwners());
    }

    public function testAnOrganizationsProjectWhoseDeleteCannotBeQueuedStays(): void
    {
        $this->addSealedProjects();
        $publisher = $this->createStub(DeletePublisher::class);
        $publisher->method('enqueue')->willReturn(false);

        $failure = null;
        try {
            $this->work($this->organization(), $this->database, $this->projectDatabase('1'), publisher: $publisher);
        } catch (\Exception $error) {
            $failure = $error->getMessage();
        }

        $this->assertSame('Failed to queue the delete of project first', $failure);
        $this->assertSame(['first', 'second', 'kept'], $this->projectIds());
        $this->assertSame(['first', 'second', 'kept'], $this->keyOwners());
    }

    public function testDeletingAnOrganizationDeletesMoreThanOnePageOfProjects(): void
    {
        $tenants = [];
        // More than find()'s default of 25
        for ($i = 1; $i <= 30; $i++) {
            $this->addSchedule("project{$i}", "function{$i}");
            $tenants[] = $this->sequence("project{$i}");
        }

        $this->assertSame($tenants, (new TestDeletes())->tenants($this->database, $this->organization()));

        $this->work($this->organization(), $this->database, $this->projectDatabase('1'));

        $this->assertSame([], $this->projectIds());
    }

    /**
     * Run a job, then the jobs it queued.
     */
    private function workWithQueued(DeleteMessage $message, ?ExecutionStore $executionStore = null): void
    {
        foreach ($this->work($message, $this->database, $this->projectDatabase('1'), $executionStore) as $job) {
            $this->work($job, $this->database, $this->projectDatabase('1'), $executionStore);
        }
    }

    /**
     * What the migration to project keys does for one project: a key, if its row is still there.
     */
    private function migrateKey(string $projectId): void
    {
        $project = $this->database->skipFilters(fn (): Document => $this->database->getDocument('projects', $projectId, forUpdate: true));
        if (!$project->isEmpty() && $this->database->getDocument('projectKeys', $project->getSequence() . '-1')->isEmpty()) {
            $this->projectKeys->create($project, 1);
        }
    }

    /**
     * The project a worker resolves for a job.
     */
    private function loadProject(DeleteMessage $job): Document
    {
        $container = new Container();
        (require __DIR__ . '/../../../../app/init/worker/message.php')($container);
        $container->set('message', fn (): Message => (new Message())->setPayload($job->toArray()), []);
        $container->set('console', fn (): Document => new Document(['$id' => 'console']), []);
        $container->set('dbForPlatform', fn (): Database => $this->database, []);

        // Nothing is cached, so the row is read; its subqueries read collections this test does not have
        $this->database->purgeCachedDocument('projects', (string) $job->project?->getId());

        return $this->database->skipFilters(fn (): Document => $container->get('project'), APP_PROJECTS_SUBQUERIES);
    }

    /**
     * @return list<string>
     */
    private function keyOwners(): array
    {
        return \array_map(
            static fn (Document $key): string => $key->getAttribute('projectId'),
            $this->database->find('projectKeys'),
        );
    }

    private function organization(): DeleteMessage
    {
        return new DeleteMessage(type: DELETE_TYPE_TEAM_PROJECTS, document: new Document(['$id' => 'team', '$sequence' => '1']));
    }

    /**
     * Two projects of one organization, and one of another, each with SMTP settings under its key.
     */
    private function addSealedProjects(): void
    {
        foreach (['first' => '1', 'second' => '1', 'kept' => '2'] as $id => $team) {
            $this->addSchedule($id, $id);
            $sealed = new Cipher($this->projectKeys)->encrypt('{"password":"secret"}', $this->sequence($id), 1);
            $project = $this->database->skipFilters(fn (): Document => $this->database->getDocument('projects', $id));
            $this->database->getAdapter()->updateDocument($this->database->getCollection('projects'), $id, new Document([
                ...$project->getArrayCopy(),
                'teamInternalId' => $team,
                'smtp' => $sealed,
            ]), true);
        }
        $this->database->purgeCachedCollection('projects');
    }

    /**
     * @return list<string>
     */
    private function projectIds(): array
    {
        return \array_map(
            static fn (Document $project): string => $project->getId(),
            $this->database->skipFilters(fn (): array => $this->database->find('projects')),
        );
    }

    /**
     * A schedule whose data is under its project's key, as the servers that write with project keys store it.
     *
     * @param array<string, mixed> $data
     * @param array<string, mixed> $attributes
     */
    private function addSealedSchedule(string $projectId, string $id, array $data, array $attributes = []): void
    {
        $this->addSchedule($projectId, $id);
        $sealed = new Cipher($this->projectKeys)->encrypt((string) \json_encode((object) $data), $this->sequence($projectId), 1);

        // Past the filters, which would encrypt it again
        $schedules = $this->database->getCollection('schedules');
        $stored = \array_find($this->storedSchedules(), static fn (Document $schedule): bool => $schedule->getAttribute('resourceId') === $id);
        $this->database->getAdapter()->updateDocument($schedules, $stored->getId(), new Document([
            ...$stored->getArrayCopy(),
            '$id' => $id,
            'data' => $sealed,
            ...$attributes,
        ]), true);
        $this->database->purgeCachedCollection('schedules');
    }

    /**
     * Remove a project and its keys, and leave its schedules.
     */
    private function dropProject(string $projectId): void
    {
        $this->database->skipFilters(fn () => $this->database->deleteDocument('projects', $projectId));
        $this->database->deleteDocuments('projectKeys', [Query::equal('projectId', [$projectId])]);
    }

    private function sequence(string $projectId): string
    {
        return (string) $this->database->skipFilters(fn (): Document => $this->database->getDocument('projects', $projectId))->getSequence();
    }

    /**
     * @return array<string, Document> By ID, as the database stores them
     */
    private function storedSchedules(): array
    {
        $schedules = $this->database->skipFilters(fn (): array => $this->database->find('schedules'));

        return \array_combine(\array_map(static fn (Document $schedule): string => $schedule->getId(), $schedules), $schedules);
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

    public function testAnExpiredCommittingTransactionIsRemoved(): void
    {
        $this->createIdleUploads([]);
        foreach (['expired' => -60, 'open' => 60] as $id => $seconds) {
            $transaction = $this->database->createDocument('transactions', new Document([
                '$id' => $id,
                'status' => 'committing',
                'operations' => 1,
                'expiresAt' => DateTime::addSeconds(new \DateTime(), $seconds),
            ]));
            $this->database->createDocument('transactionLogs', new Document([
                '$id' => $id,
                'transactionInternalId' => $transaction->getSequence(),
                'databaseInternalId' => '1',
                'collectionInternalId' => '1',
                'documentId' => 'document',
                'action' => 'update',
                'data' => ['title' => 'Staged'],
            ]));
        }

        $this->runMaintenance($this->createStub(Device::class));

        foreach (['transactions', 'transactionLogs'] as $id) {
            $left = \array_map(static fn (Document $document): string => $document->getId(), $this->database->find($id));
            $this->assertSame(['open'], $left, $id);
        }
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

        $this->runMaintenance($device, new FakeLocks(fn (string $key, int $ttl, callable $callback) => $callback($lock)));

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

    private function runMaintenance(Device $deviceForFiles, ?Locks $locks = null): void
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

    public function testDeletingAProjectDeletesEveryVersionOfItsKeysAndNoOtherProjects(): void
    {
        $projectKeys = $this->projectKeys;
        $deleted = new Document(['$id' => 'deleted', '$sequence' => '7']);
        $kept = new Document(['$id' => 'kept', '$sequence' => '8']);
        $projectKeys->create($deleted, 1);
        $projectKeys->create($deleted, 2);
        $projectKeys->create($kept, 1);
        $keptKey = $projectKeys->get($kept, 1);
        // Reading a version caches its row, so the delete has to purge it too.
        $projectKeys->get($deleted, 1);

        $this->deleteProject($deleted);

        $this->assertSame(['8-1'], \array_map(
            fn (Document $row): string => $row->getId(),
            $this->database->find('projectKeys'),
        ));
        $this->assertSame($keptKey, $projectKeys->get($kept, 1));

        foreach ([1, 2] as $version) {
            try {
                $projectKeys->get($deleted, $version);
                $this->fail("version {$version} of the deleted project's key must not resolve");
            } catch (\RuntimeException $error) {
                $this->assertSame("Project key 7-{$version} not found.", $error->getMessage());
            }
        }
    }

    public function testDeletingAProjectWithoutKeysLeavesOtherKeysAlone(): void
    {
        $projectKeys = $this->projectKeys;
        $kept = new Document(['$id' => 'kept', '$sequence' => '8']);
        $projectKeys->create($kept, 1);

        $this->deleteProject(new Document(['$id' => 'keyless', '$sequence' => '7']));

        $this->assertSame(['8-1'], \array_map(
            fn (Document $row): string => $row->getId(),
            $this->database->find('projectKeys'),
        ));
        $this->assertSame(32, \strlen($projectKeys->get($kept, 1)));
    }

    public function testAFailedKeyDeleteFailsTheJobAndItsRetryDeletesTheKeys(): void
    {
        $projectKeys = $this->projectKeys;
        $deleted = new Document(['$id' => 'deleted', '$sequence' => '7']);
        $projectKeys->create($deleted, 1);
        // The same platform rows, behind a database whose key delete times out.
        $failing = (new KeyDeleteFailingDatabase($this->database->getAdapter(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('_console')
            ->setAuthorization($this->database->getAuthorization());

        $failure = null;
        try {
            $this->deleteProject($deleted, $failing);
        } catch (\RuntimeException $error) {
            $failure = $error->getMessage();
        }
        $this->assertSame('Project key delete timed out', $failure, 'a failed key delete must fail the job');
        $this->assertSame(['7-1'], \array_map(
            fn (Document $row): string => $row->getId(),
            $this->database->find('projectKeys'),
        ));

        $this->deleteProject($deleted);

        $this->assertSame([], $this->database->find('projectKeys'));
    }

    /**
     * Run the worker's project delete as the API queues it, the project row already gone.
     */
    private function deleteProject(Document $project, ?Database $dbForPlatform = null): void
    {
        $this->work(new DeleteMessage(
            type: DELETE_TYPE_DOCUMENT,
            document: new Document([...$project->getArrayCopy(), '$collection' => DELETE_TYPE_PROJECTS]),
        ), $dbForPlatform ?? $this->database, $this->projectDatabase((string) $project->getSequence()));
    }

    /**
     * The project's own database: the cleanup lists its databases there before it drops them.
     */
    private function projectDatabase(string $sequence): Database
    {
        $dbForProject = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('_' . $sequence)
            ->setAuthorization($this->database->getAuthorization());
        $dbForProject->create();
        // CE's own collections: an image that extends this config adds collections these tests never create
        $schema = (include __DIR__ . '/../../../../app/config/collections.php')['projects']['databases'];
        $dbForProject->createCollection(Collection::create(
            id: 'databases',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));

        return $dbForProject;
    }

    /**
     * @return list<DeleteMessage> The jobs it queued
     */
    private function work(DeleteMessage $message, Database $dbForPlatform, Database $dbForProject, ?ExecutionStore $executionStore = null, ?DeletePublisher $publisher = null): array
    {
        $device = $this->createStub(Device::class);
        $jobs = [];
        if ($publisher === null) {
            $publisher = $this->createStub(DeletePublisher::class);
            $publisher->method('enqueue')->willReturnCallback(static function (DeleteMessage $job) use (&$jobs): bool {
                $jobs[] = DeleteMessage::fromArray($job->toArray());

                return true;
            });
        }
        (new Deletes())->action(
            message: (new Message())->setPayload($message->toArray()),
            project: new Document(),
            dbForPlatform: $dbForPlatform,
            getProjectDB: fn () => $dbForProject,
            getDatabasesDB: fn () => $dbForProject,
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
            publisherForDeletes: $publisher,
            publisherForUsage: $this->createStub(UsagePublisher::class),
            bus: new Bus(),
            executionStore: $executionStore ?? $this->createStub(ExecutionStore::class),
            queueForRealtime: $this->createStub(Realtime::class),
        );

        return $jobs;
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
                    'encryptionKeyVersion' => 1,
                ]));
                $this->projectKeys->create($this->database->getDocument('projects', $projectId), 1);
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
            'projectInternalId' => $this->sequence($projectId),
            'schedule' => '* * * * *',
            'active' => true,
        ]));
    }
}

final class TestDeletes extends Deletes
{
    public function stopSchedules(Database $dbForPlatform, string $projectId): void
    {
        $this->deactivateSchedules($dbForPlatform, $projectId);
    }

    /**
     * @return list<string>
     */
    public function tenants(Database $dbForPlatform, DeleteMessage $message): array
    {
        return $this->usageTenants($message->type, $message->document, $dbForPlatform);
    }
}
