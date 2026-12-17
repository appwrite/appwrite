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
use Executor\Exception as ExecutorException;
use Executor\Exception\Timeout as ExecutorTimeout;
use Executor\Executor;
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
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;
use Utopia\Database\Validator\Authorization;
use Utopia\Lock\Distributed;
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
    private const string PROJECT = 'project-1';

    private const string FUNCTION = 'fn-1';

    private const string DEPLOYMENT = 'dep-1';

    private const string LIVE = 'dep-live';

    private const string RUNTIME_DELETED = 'runtime deleted';

    private const string OVERRIDES_CLEARED = 'overrides cleared';

    private const string MARK_RELEASED = 'mark released';

    private const string POINTER_SWITCHED = 'pointer switched';

    private const string TRANSACTION_OPENED = 'transaction opened';

    private const string LEASE_RENEWED = 'lease renewed';

    private const int RUNTIME_DELETION_TIMEOUT = 30;

    private const string REDIS_FAILURE = 'Connection lost';

    private const string RESTORE_FAILURE = 'database unavailable';

    private const array PREVIEW = ['DATABASE_URL' => 'postgres://preview'];

    private Span $span;

    /** @var array<string, array<string, array<string, mixed>>> */
    private array $documents = [];

    /** @var list<string> */
    private array $steps = [];

    private bool $transaction = false;

    private int $ttl = 0;

    private bool $restorable = true;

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

    public function testAutoActivatedBuildClearsItsPreviewOverridesBeforeGoingLive(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->exactly(2))
            ->method('deleteRuntime')
            ->with(self::PROJECT, self::DEPLOYMENT)
            ->willReturnCallback(function (): bool {
                $this->assertFalse($this->transaction, 'Executor calls must not hold the activation transaction open');
                $this->steps[] = self::RUNTIME_DELETED;

                return true;
            });

        $this->finish($dbForProject, $executor);

        $this->assertSame(
            [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::RUNTIME_DELETED, self::MARK_RELEASED, self::LEASE_RENEWED, self::TRANSACTION_OPENED, self::POINTER_SWITCHED],
            $this->steps,
            'Production must never serve the preview branch\'s credentials, nor a runtime started with them',
        );
        $this->assertGreaterThan(2 * self::RUNTIME_DELETION_TIMEOUT, $this->ttl, 'A renewed lease must outlast both runtime deletions');
        $this->assertSame([], $this->documents['deployments'][self::DEPLOYMENT]['overrides']);
        $this->assertFalse($this->documents['deployments'][self::DEPLOYMENT]['runtimeDropPending'], 'A dropped runtime leaves nothing for the next activation to drop');
        $this->assertSame(self::DEPLOYMENT, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testAutoActivationWhoseLeaseLapsedWhileClearingIsRequeuedWithoutGoingLive(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnCallback(function (): bool {
            $this->steps[] = self::RUNTIME_DELETED;

            return true;
        });
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->once())->method('enqueue')->willReturn(true);

        $this->finish($dbForProject, $executor, renewals: [true, false], publisherForJobs: $publisherForJobs);

        $this->assertSame(
            [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::RUNTIME_DELETED, self::MARK_RELEASED, self::LEASE_RENEWED],
            $this->steps,
            'Another holder may own the deployment once the lease lapses, so activation must not commit',
        );
        $this->assertSame([], $this->documents['deployments'][self::DEPLOYMENT]['overrides'], 'The requeued callback finds nothing left to clear');
        $this->assertSame('building', $this->documents['deployments'][self::DEPLOYMENT]['status']);
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testAutoActivationWhoseLeaseLapsedBeforeClearingDoesNotTouchTheRuntime(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->never())->method('deleteRuntime');
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->once())->method('enqueue')->willReturn(true);

        $this->finish($dbForProject, $executor, renewals: [false], publisherForJobs: $publisherForJobs);

        $this->assertSame([self::LEASE_RENEWED], $this->steps);
        $this->assertSame(self::PREVIEW, $this->documents['deployments'][self::DEPLOYMENT]['overrides']);
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testAutoActivatedBuildWithoutPreviewStateGoesLiveWithoutTheExecutorOrTheLease(): void
    {
        $dbForProject = $this->builtFunction([]);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->never())->method($this->anything());

        $this->finish($dbForProject, $executor);

        $this->assertSame([self::TRANSACTION_OPENED, self::POINTER_SWITCHED], $this->steps, 'A plain deployment activates as it always did');
        $this->assertSame('ready', $this->documents['deployments'][self::DEPLOYMENT]['status']);
        $this->assertSame(self::DEPLOYMENT, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testAutoActivatedBuildWithoutPreviewStateGoesLiveWhileTheExecutorIsDown(): void
    {
        $dbForProject = $this->builtFunction([]);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willThrowException(new ExecutorException('executor unavailable', 503));

        $this->finish($dbForProject, $executor);

        $deployment = $this->documents['deployments'][self::DEPLOYMENT];
        $this->assertSame([self::TRANSACTION_OPENED, self::POINTER_SWITCHED], $this->steps);
        $this->assertSame('ready', $deployment['status']);
        $this->assertStringNotContainsString('Automatic activation skipped', (string) $deployment['buildLogs']);
        $this->assertSame(self::DEPLOYMENT, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testAutoActivationOfAMarkedBuildThatCannotDropTheRuntimeKeepsTheMarkWithoutGoingLive(): void
    {
        $dbForProject = $this->builtFunction([], pending: true);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willThrowException(new ExecutorException('executor unavailable', 503));
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->never())->method('enqueue');

        $this->finish($dbForProject, $executor, publisherForJobs: $publisherForJobs);

        $deployment = $this->documents['deployments'][self::DEPLOYMENT];
        $this->assertSame([self::LEASE_RENEWED, self::LEASE_RENEWED, self::TRANSACTION_OPENED], $this->steps, 'The pointer must never switch to a deployment whose runtime was not dropped');
        $this->assertSame('ready', $deployment['status']);
        $this->assertTrue($deployment['runtimeDropPending'], 'A manual activation must still drop the runtime');
        $this->assertStringContainsString(
            'Automatic activation skipped: the previous runtime could not be stopped. Activate this deployment manually.',
            (string) $deployment['buildLogs'],
        );
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
        $this->assertSame('executor unavailable', $this->span->get('activation.skipped'));
    }

    public function testAutoActivationRequeuedAfterTheOverridesWereRemovedDropsTheRuntimeBeforeGoingLive(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $this->restorable = false;
        $deletions = 0;
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnCallback(function () use (&$deletions): bool {
            $this->assertFalse($this->transaction, 'Executor calls must not hold the activation transaction open');
            if (++$deletions === 2) {
                throw new ExecutorTimeout('Executor request timed out after 30 seconds');
            }
            $this->steps[] = self::RUNTIME_DELETED;

            return true;
        });
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->once())->method('enqueue')->willReturn(true);

        $this->finish($dbForProject, $executor, renewals: [true, false], publisherForJobs: $publisherForJobs);

        $this->assertSame([self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::LEASE_RENEWED], $this->steps);
        $this->assertSame('building', $this->documents['deployments'][self::DEPLOYMENT]['status'], 'The lost lease requeues the callback');
        $this->assertSame([], $this->documents['deployments'][self::DEPLOYMENT]['overrides'], 'The requeued callback finds no overrides left');
        $this->assertTrue($this->documents['deployments'][self::DEPLOYMENT]['runtimeDropPending'], 'The mark stored with the clear outlives the failed drop');

        $this->steps = [];
        $this->finish($dbForProject, $executor);

        $this->assertSame(
            [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::MARK_RELEASED, self::LEASE_RENEWED, self::TRANSACTION_OPENED, self::POINTER_SWITCHED],
            $this->steps,
            'The retry must drop the runtime that may still hold the preview credentials before going live',
        );
        $this->assertFalse($this->documents['deployments'][self::DEPLOYMENT]['runtimeDropPending']);
        $this->assertSame('ready', $this->documents['deployments'][self::DEPLOYMENT]['status']);
        $this->assertSame(self::DEPLOYMENT, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    /**
     * @return \Iterator<string, array{int, ExecutorException, list<string>}>
     */
    public static function runtimeFailures(): \Iterator
    {
        yield 'first deletion unavailable' => [1, new ExecutorException('executor unavailable', 503), [self::LEASE_RENEWED, self::LEASE_RENEWED, self::TRANSACTION_OPENED]];
        yield 'second deletion timed out' => [2, new ExecutorTimeout('Executor request timed out after 30 seconds'), [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::LEASE_RENEWED, self::TRANSACTION_OPENED]];
    }

    /**
     * @param list<string> $expected
     */
    #[DataProvider('runtimeFailures')]
    public function testAutoActivationThatCannotDropTheRuntimeKeepsTheBuildWithoutGoingLive(int $failing, ExecutorException $error, array $expected): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $deletions = 0;
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnCallback(function () use (&$deletions, $failing, $error): bool {
            if (++$deletions === $failing) {
                throw $error;
            }
            $this->steps[] = self::RUNTIME_DELETED;

            return true;
        });
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->never())->method('enqueue');

        $this->finish($dbForProject, $executor, publisherForJobs: $publisherForJobs);

        $deployment = $this->documents['deployments'][self::DEPLOYMENT];
        $this->assertSame($expected, $this->steps, 'The pointer must never switch to a deployment whose overrides were not cleared');
        $this->assertSame('ready', $deployment['status'], 'A rejected callback is never redelivered, so the build outcome must still be written');
        $this->assertStringContainsString(
            'Automatic activation skipped: the previous runtime could not be stopped. Activate this deployment manually.',
            (string) $deployment['buildLogs'],
        );
        $this->assertSame(self::PREVIEW, $deployment['overrides'], 'Manual activation must still see the overrides, so it clears it');
        $this->assertFalse($deployment['runtimeDropPending']);
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
        $this->assertSame($error->getMessage(), $this->span->get('activation.skipped'));
    }

    public function testAutoActivationWhoseLeaseLapsedAfterAFailedClearIsRequeuedWithoutFinalizing(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willThrowException(new ExecutorException('executor unavailable', 503));
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->once())->method('enqueue')->willReturn(true);

        $this->finish($dbForProject, $executor, renewals: [true, false], publisherForJobs: $publisherForJobs);

        $this->assertSame([self::LEASE_RENEWED, self::LEASE_RENEWED], $this->steps);
        $this->assertSame('building', $this->documents['deployments'][self::DEPLOYMENT]['status'], 'The requeued callback finalizes the build itself');
        $this->assertSame(self::PREVIEW, $this->documents['deployments'][self::DEPLOYMENT]['overrides'], 'The requeued callback clears the overrides again');
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testAutoActivationWhosePreviewOverridesWereRemovedFinalizesWithoutGoingLive(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $this->restorable = false;
        $deletions = 0;
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnCallback(function () use (&$deletions): bool {
            if (++$deletions === 2) {
                throw new ExecutorTimeout('Executor request timed out after 30 seconds');
            }
            $this->steps[] = self::RUNTIME_DELETED;

            return true;
        });
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->never())->method('enqueue');

        $this->finish($dbForProject, $executor, publisherForJobs: $publisherForJobs);

        $deployment = $this->documents['deployments'][self::DEPLOYMENT];
        $this->assertSame(
            [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::LEASE_RENEWED, self::TRANSACTION_OPENED],
            $this->steps,
            'A runtime that may still hold the preview credentials must never go live',
        );
        $this->assertSame('ready', $deployment['status'], 'The build outcome must be recorded, not left building');
        $this->assertSame([], $deployment['overrides']);
        $this->assertTrue($deployment['runtimeDropPending'], 'A manual activation must drop the runtime the failed restore left behind');
        $this->assertStringContainsString(
            'Automatic activation skipped: the preview overrides were removed, but the previous runtime could not be stopped. Activate this deployment manually, or redeploy from the git branch to restore its preview variables.',
            (string) $deployment['buildLogs'],
        );
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
        $this->assertSame(self::RESTORE_FAILURE, $this->span->get('activation.skipped.cause'));
    }

    /**
     * @return \Iterator<string, array{list<bool|\Throwable>, bool, list<string>, array<string, string>}>
     */
    public static function leaseFailures(): \Iterator
    {
        yield 'renewal before the clear' => [[new \RedisException(self::REDIS_FAILURE)], true, [self::LEASE_RENEWED], self::PREVIEW];
        yield 'renewal after the clear' => [[true, new \RedisException(self::REDIS_FAILURE)], true, [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::RUNTIME_DELETED, self::MARK_RELEASED, self::LEASE_RENEWED], []];
        yield 'renewal after the clear, with the release failing too' => [[true, new \RedisException(self::REDIS_FAILURE)], false, [self::LEASE_RENEWED, self::RUNTIME_DELETED, self::OVERRIDES_CLEARED, self::RUNTIME_DELETED, self::MARK_RELEASED, self::LEASE_RENEWED], []];
    }

    /**
     * @param list<bool|\Throwable> $renewals
     * @param list<string> $expected
     * @param array<string, string> $overrides
     */
    #[DataProvider('leaseFailures')]
    public function testAutoActivationWhoseLeaseCouldNotBeRenewedIsRequeuedWithoutGoingLive(array $renewals, bool $releasable, array $expected, array $overrides): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnCallback(function (): bool {
            $this->steps[] = self::RUNTIME_DELETED;

            return true;
        });
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->once())->method('enqueue')->willReturn(true);

        $this->finish($dbForProject, $executor, renewals: $renewals, publisherForJobs: $publisherForJobs, releasable: $releasable);

        $this->assertSame($expected, $this->steps, 'Nothing may commit under a lease that could not be renewed');
        $this->assertSame('building', $this->documents['deployments'][self::DEPLOYMENT]['status'], 'The requeued callback finalizes the build itself');
        $this->assertSame($overrides, $this->documents['deployments'][self::DEPLOYMENT]['overrides'], 'The requeued callback repeats the runtime drop, which is idempotent');
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    public function testCallbackWhoseLockCouldNotBeAcquiredIsRequeuedUntouched(): void
    {
        $dbForProject = $this->builtFunction(self::PREVIEW);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->never())->method('deleteRuntime');
        $publisherForJobs = $this->createMock(JobsPublisher::class);
        $publisherForJobs->expects($this->once())->method('enqueue')->willReturn(true);

        $this->finish($dbForProject, $executor, publisherForJobs: $publisherForJobs, acquisition: new \RedisException(self::REDIS_FAILURE));

        $this->assertSame([], $this->steps);
        $this->assertSame('building', $this->documents['deployments'][self::DEPLOYMENT]['status']);
        $this->assertSame(self::PREVIEW, $this->documents['deployments'][self::DEPLOYMENT]['overrides']);
        $this->assertSame(self::LIVE, $this->documents['functions'][self::FUNCTION]['deploymentId']);
    }

    /**
     * A function deployment that asked to be activated, built and only waiting
     * for its exit callback to go live.
     *
     * @param array<string, string> $overrides
     */
    private function builtFunction(array $overrides, bool $pending = false): Database
    {
        $this->documents = [
            'functions' => [
                self::FUNCTION => [
                    '$id' => self::FUNCTION,
                    '$sequence' => '1',
                    '$collection' => 'functions',
                    'deploymentId' => self::LIVE,
                    'deploymentInternalId' => '10',
                    'scheduleId' => '',
                ],
            ],
            'deployments' => [
                self::DEPLOYMENT => [
                    '$id' => self::DEPLOYMENT,
                    '$sequence' => '11',
                    '$collection' => 'deployments',
                    'resourceId' => self::FUNCTION,
                    'resourceInternalId' => '1',
                    'resourceType' => 'functions',
                    'type' => 'manual',
                    'status' => 'building',
                    'activate' => true,
                    'buildPath' => '/storage/builds/' . self::DEPLOYMENT . '.tar.gz',
                    'buildStartedAt' => DateTime::now(),
                    'buildEndedAt' => DateTime::now(),
                    'buildDuration' => null,
                    'overrides' => $overrides,
                    'runtimeDropPending' => $pending,
                ],
            ],
        ];

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('withTransaction')->willReturnCallback(function (callable $callback): mixed {
            $this->steps[] = self::TRANSACTION_OPENED;
            $this->transaction = true;

            try {
                return $callback();
            } finally {
                $this->transaction = false;
            }
        });
        $dbForProject->method('getDocument')->willReturnCallback(
            fn (string $collection, string $id): Document => new Document($this->documents[$collection][$id] ?? [])
        );
        $dbForProject->method('findOne')->willReturnCallback(
            fn (string $collection): Document => new Document($this->documents[$collection][self::DEPLOYMENT] ?? [])
        );
        $dbForProject->method('updateDocuments')->willReturnCallback(function (string $collection, Document $updates): int {
            foreach ($this->documents[$collection] as $id => $document) {
                $this->documents[$collection][$id] = [...$document, ...$updates->getArrayCopy()];
            }

            return \count($this->documents[$collection]);
        });
        $dbForProject->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $update): Document {
            $changes = $update->getArrayCopy();
            if ($collection === 'deployments' && \array_key_exists('overrides', $changes) && $changes['overrides'] === []) {
                $this->steps[] = self::OVERRIDES_CLEARED;
            }
            if ($collection === 'deployments' && $changes === ['runtimeDropPending' => false]) {
                $this->steps[] = self::MARK_RELEASED;
            }
            if (! $this->restorable && $collection === 'deployments' && ($changes['overrides'] ?? []) !== []) {
                throw new DatabaseException(self::RESTORE_FAILURE);
            }
            if ($collection === 'functions' && \array_key_exists('deploymentId', $changes)) {
                $this->steps[] = self::POINTER_SWITCHED;
            }
            $this->documents[$collection][$id] = [...$this->documents[$collection][$id], ...$changes];

            return new Document($this->documents[$collection][$id]);
        });

        return $dbForProject;
    }

    /**
     * @param list<bool|\Throwable> $renewals Whether each lease renewal finds the lease still held, or what it throws
     */
    private function finish(Database $dbForProject, Executor $executor, array $renewals = [true, true], ?JobsPublisher $publisherForJobs = null, bool $releasable = true, ?\Throwable $acquisition = null): void
    {
        $deviceForBuilds = $this->createStub(Device::class);
        $deviceForBuilds->method('getType')->willReturn(DeviceType::S3);
        $deviceForBuilds->method('exists')->willReturn(true);
        $deviceForBuilds->method('getFileSize')->willReturn(1000);
        $project = new Document(['$id' => self::PROJECT, '$sequence' => '7']);

        $this->deliver(
            message: $this->message(CallbackEvent::Exit->value, ['jobId' => 'job-1', 'exitCode' => 0, 'image' => 'node', 'durationSeconds' => 12.0], $project),
            project: $project,
            dbForProject: $dbForProject,
            dbForPlatform: $this->createStub(Database::class),
            deviceForBuilds: $deviceForBuilds,
            locks: $this->leased($renewals, $releasable, $acquisition),
            realtime: $this->createStub(Realtime::class),
            executor: $executor,
            publisherForJobs: $publisherForJobs,
        );
    }

    /**
     * A distributed lock over Redis that hands its lease to the callback, as
     * the worker's locks resource does.
     *
     * @param list<bool|\Throwable> $renewals
     */
    private function leased(array $renewals, bool $releasable = true, ?\Throwable $acquisition = null): callable
    {
        $redis = $this->createStub(\Redis::class);
        if ($acquisition === null) {
            $redis->method('set')->willReturn(true);
        } else {
            $redis->method('set')->willThrowException($acquisition);
        }
        $redis->method('eval')->willReturnCallback(function (string $script) use (&$renewals, $releasable): int {
            if (!\str_contains($script, 'expire')) {
                if (! $releasable) {
                    throw new \RedisException(self::REDIS_FAILURE);
                }

                return 1;
            }

            $this->steps[] = self::LEASE_RENEWED;
            $renewal = \array_shift($renewals);

            if ($renewal instanceof \Throwable) {
                throw $renewal;
            }

            return $renewal === false ? 0 : 1;
        });

        return function (string $key, int $ttl, callable $apply) use ($redis): mixed {
            $this->ttl = $ttl;
            $lease = new Distributed($redis, $key, ttl: $ttl);

            return $lease->withLock(fn (): mixed => $apply($lease));
        };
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
        ?Executor $executor = null,
        ?JobsPublisher $publisherForJobs = null,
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
            publisherForJobs: $publisherForJobs ?? $this->createStub(JobsPublisher::class),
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
            executor: $executor ?? $this->createStub(Executor::class),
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
