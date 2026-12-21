<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Functions\Workers;

use Appwrite\Event\Event;
use Appwrite\Event\Message\Jobs as JobsMessage;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Jobs as JobsPublisher;
use Appwrite\Event\Publisher\Screenshot as ScreenshotPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Webhook;
use Appwrite\Platform\Modules\Functions\Workers\Jobs;
use Appwrite\Usage\Context as UsageContext;
use Appwrite\Vcs\Factory as VcsFactory;
use OpenRuntimes\Orchestrator\Enum\CallbackEvent;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Usage\CapturingPublisher;
use Utopia\Bus\Bus;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Queue\Message;
use Utopia\Queue\PermanentFailure;
use Utopia\Queue\Queue;
use Utopia\Span\Span;
use Utopia\Span\Storage\Memory as SpanMemory;
use Utopia\Storage\Device;
use Utopia\Storage\DeviceType;

require_once __DIR__ . '/../../../../../../app/init.php';

final class JobsTest extends TestCase
{
    private Span $span;

    protected function setUp(): void
    {
        Span::setStorage(new SpanMemory());
        $this->span = Span::init('test.jobs');
    }

    protected function tearDown(): void
    {
        Span::setStorage(null);
    }

    /**
     * @return \Iterator<string, array{string, array<string, mixed>}>
     */
    public static function callbacks(): \Iterator
    {
        yield 'log' => [CallbackEvent::Log->value, ['jobId' => 'job-1', 'lines' => ['npm install'], 'stream' => 'stdout']];
        yield 'exit' => [CallbackEvent::Exit->value, ['jobId' => 'job-1', 'exitCode' => 0, 'image' => 'node', 'durationSeconds' => 12.0]];
        yield 'complete' => [CallbackEvent::Complete->value, ['jobId' => 'job-1']];
    }

    /**
     * The worker resolves a deleted project to an empty document and hands it the
     * platform database, which has no deployments: every attempt would fail.
     *
     * @param array<string, mixed> $data
     */
    #[DataProvider('callbacks')]
    public function testCallbackForDeletedProjectIsAcknowledged(string $callback, array $data): void
    {
        $dbForPlatform = $this->database('_console', []);
        $locked = 0;
        $locks = function (string $key, int $ttl, callable $apply) use (&$locked): mixed {
            $locked++;

            return $apply();
        };
        $deviceForBuilds = $this->createMock(Device::class);
        $deviceForBuilds->method('getType')->willReturn(DeviceType::S3);
        $deviceForBuilds->expects($this->never())->method('deletePath');
        $realtime = $this->createMock(Realtime::class);
        $realtime->expects($this->never())->method('trigger');

        $this->deliver(
            message: $this->message($callback, $data, new Document(['$id' => 'gone', '$sequence' => '7'])),
            project: new Document(),
            dbForProject: $dbForPlatform,
            dbForPlatform: $dbForPlatform,
            deviceForBuilds: $deviceForBuilds,
            locks: $locks,
            realtime: $realtime,
        );

        $this->assertSame(0, $locked);
        $this->assertSame('gone', $this->span->get('project.id'));
        $this->assertSame('dep-1', $this->span->get('deployment.id'));
        $this->assertSame('deleted', $this->span->get('skipped'));
    }

    /**
     * Completion waits for the remote output, which a deleted deployment never
     * delivers; the deletion lands while the callback holds the lock.
     */
    public function testCompleteForDeploymentDeletedMidCallbackIsAcknowledged(): void
    {
        $dbForProject = new DeletingDatabase(new Memory(), new Cache(new MemoryCache()));
        $this->prepare($dbForProject, '_7', ['deployments']);
        $dbForProject->createDocument('deployments', new Document([
            '$id' => 'dep-1',
            'resourceId' => 'fn-1',
            'resourceInternalId' => '1',
            'resourceType' => 'functions',
            'type' => 'manual',
            'status' => 'building',
        ]));

        $deleted = [];
        $deviceForBuilds = $this->createStub(Device::class);
        $deviceForBuilds->method('getType')->willReturn(DeviceType::S3);
        $deviceForBuilds->method('exists')->willReturn(false);
        $deviceForBuilds->method('deletePath')->willReturnCallback(function (string $path) use (&$deleted): bool {
            $deleted[] = $path;

            return true;
        });
        $realtime = $this->createMock(Realtime::class);
        $realtime->expects($this->never())->method('trigger');

        $this->deliver(
            message: $this->message(CallbackEvent::Complete->value, ['jobId' => 'job-1'], new Document(['$id' => 'project-1', '$sequence' => '7'])),
            project: new Document(['$id' => 'project-1', '$sequence' => '7']),
            dbForProject: $dbForProject,
            dbForPlatform: $this->database('_console', []),
            deviceForBuilds: $deviceForBuilds,
            locks: fn (string $key, int $ttl, callable $apply): mixed => $apply(),
            realtime: $realtime,
        );

        $this->assertTrue($dbForProject->getDocument('deployments', 'dep-1')->isEmpty());
        $this->assertSame(['dep-1'], $deleted, 'the build directory of the deleted deployment is still removed');
        $this->assertSame('deleted', $this->span->get('skipped'));
    }

    /**
     * @return \Iterator<string, array{list<array{string, array<string, mixed>, string}>, int}>
     */
    public static function billing(): \Iterator
    {
        $exit = [CallbackEvent::Exit->value, ['jobId' => 'job-1', 'exitCode' => 0, 'image' => 'node', 'durationSeconds' => 12.0], '2026-01-01T00:00:40.000000000Z'];
        $failed = [CallbackEvent::Exit->value, ['jobId' => 'job-1', 'exitCode' => 1, 'image' => 'node', 'durationSeconds' => 12.0, 'error' => ['code' => 'job_exit_nonzero', 'message' => 'job exited with code 1']], '2026-01-01T00:00:40.000000000Z'];
        $complete = [CallbackEvent::Complete->value, ['jobId' => 'job-1'], '2026-01-01T00:01:00.000000000Z'];

        yield 'exit then complete' => [[$exit, $complete], 60];
        yield 'complete then exit' => [[$complete, $exit], 60];
        yield 'failed exit then complete' => [[$failed, $complete], 60];
        yield 'failed exit whose complete is lost' => [[$failed], 40];
        yield 'failed output, exit, then complete' => [[[CallbackEvent::Artifact->value, ['jobId' => 'job-1', 'artifactId' => 'output', 'artifactType' => 'upload', 'status' => 'failed', 'error' => ['code' => 'upload_failed', 'message' => 'upload failed']], '2026-01-01T00:00:50.000000000Z'], $exit, $complete], 60];
        // Pending until the Job's deadline (the build timeout) during a capacity shortage: nothing ran.
        yield 'job that never started' => [[[CallbackEvent::Exit->value, ['jobId' => 'job-1', 'exitCode' => -1, 'image' => 'node', 'durationSeconds' => 0.0, 'error' => ['code' => 'job_failed', 'message' => 'job failed before it could start']], '2026-01-01T00:15:00.000000000Z']], 0];
    }

    /**
     * Build time is billed from the submit to the complete callback, timed by
     * when the jobs-service emitted each callback, whatever order they arrive in.
     *
     * @param list<array{string, array<string, mixed>, string}> $callbacks
     */
    #[DataProvider('billing')]
    public function testBuildIsBilledFromSubmitToComplete(array $callbacks, int $duration): void
    {
        $project = new Document(['$id' => 'project-1', '$sequence' => '7']);
        $dbForProject = $this->database('_7', ['deployments', 'functions']);
        $dbForProject->createDocument('deployments', new Document([
            '$id' => 'dep-1',
            'resourceId' => 'fn-1',
            'resourceInternalId' => '1',
            'resourceType' => 'functions',
            'type' => 'manual',
            'status' => 'building',
            'buildStartedAt' => '2026-01-01T00:00:00.000+00:00',
        ]));
        $deviceForBuilds = $this->createStub(Device::class);
        $deviceForBuilds->method('getType')->willReturn(DeviceType::Local);

        foreach ($callbacks as [$callback, $data, $time]) {
            try {
                $this->deliver(
                    message: $this->message($callback, $data, $project, $time),
                    project: $project,
                    dbForProject: $dbForProject,
                    dbForPlatform: $this->database('_console', []),
                    deviceForBuilds: $deviceForBuilds,
                    locks: fn (string $key, int $ttl, callable $apply): mixed => $apply(),
                    realtime: $this->createStub(Realtime::class),
                );
            } catch (PermanentFailure) {
                // A failed artifact is reported once the deployment is updated.
            }
        }

        $this->assertSame($duration, $dbForProject->getDocument('deployments', 'dep-1')->getAttribute('buildDuration'));
    }

    /**
     * A failed build is billed at its exit, so a lost complete cannot leave it
     * unbilled; its complete then bills only the output upload.
     */
    public function testFailedBuildIsBilledAtExitThenForItsUpload(): void
    {
        $project = new Document(['$id' => 'project-1', '$sequence' => '7']);
        $dbForProject = $this->database('_7', ['deployments', 'functions', 'variables']);
        $dbForProject->createDocument('functions', new Document(['$id' => 'fn-1', 'enabled' => true, 'live' => true, 'logging' => true]));
        $dbForProject->createDocument('deployments', new Document([
            '$id' => 'dep-1',
            'resourceId' => 'fn-1',
            'resourceInternalId' => '1',
            'resourceType' => 'functions',
            'type' => 'manual',
            'status' => 'building',
            'buildStartedAt' => '2026-01-01T00:00:00.000+00:00',
        ]));
        $deviceForBuilds = $this->createStub(Device::class);
        $deviceForBuilds->method('getType')->willReturn(DeviceType::Local);
        $publisher = new CapturingPublisher();

        foreach ([
            [CallbackEvent::Exit->value, ['jobId' => 'job-1', 'exitCode' => 1, 'image' => 'node', 'durationSeconds' => 12.0, 'error' => ['code' => 'job_exit_nonzero', 'message' => 'job exited with code 1']], '2026-01-01T00:00:40.000000000Z'],
            [CallbackEvent::Complete->value, ['jobId' => 'job-1'], '2026-01-01T00:01:00.000000000Z'],
        ] as [$callback, $data, $time]) {
            $this->deliver(
                message: $this->message($callback, $data, $project, $time),
                project: $project,
                dbForProject: $dbForProject,
                dbForPlatform: $this->database('_console', []),
                deviceForBuilds: $deviceForBuilds,
                locks: fn (string $key, int $ttl, callable $apply): mixed => $apply(),
                realtime: $this->createStub(Realtime::class),
                publisherForUsage: new UsagePublisher($publisher, new Queue('v1-usage')),
                usage: new UsageContext(),
            );
        }

        $billed = [];
        foreach ($publisher->published as $message) {
            $values = [];
            foreach ($message['metrics'] as $metric) {
                $values[$metric['key']] = ($values[$metric['key']] ?? 0) + $metric['value'];
            }
            $billed[] = $values;
        }
        $this->assertCount(2, $billed);
        $this->assertSame(40000, $billed[0][METRIC_BUILDS_COMPUTE] ?? null);
        $this->assertSame(1, $billed[0][METRIC_BUILDS_FAILED] ?? null);
        $this->assertSame(20000, $billed[1][METRIC_BUILDS_COMPUTE] ?? null);
        $this->assertArrayNotHasKey(METRIC_BUILDS_FAILED, $billed[1], 'the build is counted once');
    }

    /**
     * @param array<string, mixed> $data
     */
    private function message(string $callback, array $data, Document $project, string $time = ''): Message
    {
        return (new Message())->setPayload((new JobsMessage(
            project: $project,
            id: 'event-1',
            event: $callback,
            data: [...$data, 'meta' => ['deploymentId' => 'dep-1']],
            time: $time,
        ))->toArray());
    }

    /**
     * @param list<string> $collections
     */
    private function database(string $namespace, array $collections): Database
    {
        $database = new Database(new Memory(), new Cache(new MemoryCache()));
        $this->prepare($database, $namespace, $collections);

        return $database;
    }

    /**
     * @param list<string> $collections
     */
    private function prepare(Database $database, string $namespace, array $collections): void
    {
        // Workers run with authorization disabled, as app/worker.php sets it up.
        $authorization = new Authorization();
        $authorization->disable();

        $database
            ->setDatabase('appwrite')
            ->setNamespace($namespace)
            ->setAuthorization($authorization)
            ->create();

        $config = Config::getParam('collections', [])['projects'];
        foreach ($collections as $id) {
            $database->createCollection(Collection::create(
                id: $id,
                attributes: $config[$id]['attributes'],
                indexes: $config[$id]['indexes'],
            ));
        }
    }

    private function deliver(
        Message $message,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        Device $deviceForBuilds,
        callable $locks,
        Realtime $realtime,
        ?UsagePublisher $publisherForUsage = null,
        ?UsageContext $usage = null,
    ): void {
        $device = $this->createStub(Device::class);

        (new Jobs())->action(
            message: $message,
            project: $project,
            dbForProject: $dbForProject,
            dbForPlatform: $dbForPlatform,
            queueForRealtime: $realtime,
            queueForEvents: $this->createStub(Event::class),
            queueForWebhooks: $this->createStub(Webhook::class),
            publisherForFunctions: $this->createStub(FunctionPublisher::class),
            publisherForJobs: $this->createStub(JobsPublisher::class),
            publisherForScreenshots: $this->createStub(ScreenshotPublisher::class),
            publisherForUsage: $publisherForUsage ?? $this->createStub(UsagePublisher::class),
            usage: $usage ?? $this->createStub(UsageContext::class),
            deviceForBuilds: $deviceForBuilds,
            deviceForFunctions: $device,
            deviceForSites: $device,
            vcsFactory: $this->createStub(VcsFactory::class),
            cache: new Cache(new MemoryCache()),
            locks: $locks,
            platform: [],
            plan: [],
            bus: new Bus(),
        );
    }
}

/**
 * Stands in for the deletes worker removing the deployment while a callback for
 * it is being applied.
 */
final class DeletingDatabase extends Database
{
    public function updateDocuments(string $collection, Document $updates, array $queries = [], int $batchSize = self::BATCH_SIZE, ?callable $onNext = null): int
    {
        if ($collection === 'deployments') {
            $this->deleteDocument('deployments', 'dep-1');
        }

        return parent::updateDocuments($collection, $updates, $queries, $batchSize, $onNext);
    }
}
