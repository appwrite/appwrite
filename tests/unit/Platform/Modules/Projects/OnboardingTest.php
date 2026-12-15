<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Projects;

use Appwrite\Locking\Lock;
use Appwrite\Platform\Modules\Projects\Onboarding;
use PHPUnit\Framework\Attributes\AllowMockObjectsWithoutExpectations;
use PHPUnit\Framework\MockObject\Stub;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Lock\Lock as UtopiaLock;
use Utopia\Telemetry\Adapter\None as NoTelemetry;

#[AllowMockObjectsWithoutExpectations]
final class OnboardingTest extends TestCase
{
    private const string COMPLETED_AT = '2026-12-15T08:00:00.000+00:00';

    private ProjectStore $store;

    private Onboarding $onboarding;

    private ?string $lockKey = null;

    /**
     * Runs while the skip waits for the onboarding lock, as the api shutdown hook would.
     */
    private ?\Closure $whileWaiting = null;

    protected function setUp(): void
    {
        $this->store = new ProjectStore(new Document([
            '$id' => 'stagesProject',
            '$sequence' => '7',
            'onboarding' => [],
        ]));
        $this->lockKey = null;
        $this->whileWaiting = null;

        $lock = new Lock(
            function (string $key, int $ttl, \Closure $callback): mixed {
                $this->lockKey = $key;

                return $callback(new WaitingLock($this->whileWaiting));
            },
            new NoTelemetry(),
            $this->store->project,
        );

        $this->onboarding = new Onboarding($this->store->wire($this->createStub(Database::class)), $lock);
    }

    public function testSkipMarksAPendingStageSkipped(): void
    {
        $row = $this->onboarding->skip($this->store->read(), 'app.request', ACTOR_TYPE_ADMIN);

        $this->assertSame('lock:platform:7:onboarding', $this->lockKey);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $row['status'] ?? null);
        $this->assertSame(ACTOR_TYPE_ADMIN, $row['actorType'] ?? null);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $this->store->stage('app.request')['status'] ?? null);
    }

    public function testSkipKeepsAStageCompletedWhileItWaitedForTheLock(): void
    {
        $project = $this->store->read();
        $this->whileWaiting = fn () => $this->store->complete('app.request', self::COMPLETED_AT);

        $row = $this->onboarding->skip($project, 'app.request', ACTOR_TYPE_ADMIN);

        $this->assertSame(0, $this->store->writes);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $row['status'] ?? null);
        $this->assertSame(self::COMPLETED_AT, $row['at'] ?? null);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $this->store->stage('app.request')['status'] ?? null);
    }

    public function testSkipKeepsOtherStagesCompletedWhileItWaitedForTheLock(): void
    {
        $project = $this->store->read();
        $this->whileWaiting = fn () => $this->store->complete('tablesDB.create', self::COMPLETED_AT);

        $row = $this->onboarding->skip($project, 'app.request', ACTOR_TYPE_ADMIN);

        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $row['status'] ?? null);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $this->store->stage('app.request')['status'] ?? null);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $this->store->stage('tablesDB.create')['status'] ?? null);
    }

    public function testSkipOfACompletedStageChangesNothing(): void
    {
        $this->store->complete('app.request', self::COMPLETED_AT);

        $row = $this->onboarding->skip($this->store->read(), 'app.request', ACTOR_TYPE_ADMIN);

        $this->assertNull($this->lockKey);
        $this->assertSame(0, $this->store->writes);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $row['status'] ?? null);
        $this->assertSame(self::COMPLETED_AT, $row['at'] ?? null);
    }

    public function testRowIsNullWhileTheStageIsPending(): void
    {
        $this->assertNull(Onboarding::row($this->store->read(), 'app.request'));
    }
}

/**
 * The platform database's projects collection, holding one project in memory.
 */
final class ProjectStore
{
    public int $writes = 0;

    public function __construct(public readonly Document $project)
    {
    }

    public function wire(Database&Stub $database): Database
    {
        $database->method('getDocument')->willReturnCallback(
            fn (string $collection, string $id): Document => $collection === 'projects' && $id === $this->project->getId()
                ? $this->read()
                : new Document()
        );
        $database->method('updateDocument')->willReturnCallback(
            function (string $collection, string $id, Document $changes): Document {
                $this->writes++;
                foreach ($changes->getArrayCopy() as $key => $value) {
                    $this->project->setAttribute($key, $value);
                }

                return $this->read();
            }
        );
        $database->method('skipFilters')->willReturnCallback(fn (callable $callback): mixed => $callback());

        return $database;
    }

    public function read(): Document
    {
        return new Document($this->project->getArrayCopy());
    }

    /**
     * @return array<string, mixed>|null
     */
    public function stage(string $stageId): ?array
    {
        return $this->project->getAttribute('onboarding', [])[$stageId] ?? null;
    }

    public function complete(string $stageId, string $at): void
    {
        $byMethod = $this->project->getAttribute('onboarding', []);
        $byMethod[$stageId] = [
            'status' => ONBOARDING_STATUS_COMPLETED,
            'at' => $at,
            'actorType' => ACTOR_TYPE_GUEST,
        ];
        $this->project->setAttribute('onboarding', $byMethod);
    }
}

/**
 * A lock that runs a callback before it is acquired: what other requests did while this one waited.
 */
final class WaitingLock implements UtopiaLock
{
    public function __construct(private readonly ?\Closure $whileWaiting)
    {
    }

    public function acquire(float $timeout = 0.0): bool
    {
        if ($this->whileWaiting !== null) {
            ($this->whileWaiting)();
        }

        return true;
    }

    public function tryAcquire(): bool
    {
        return $this->acquire();
    }

    public function release(): void
    {
    }

    public function withLock(callable $callback, float $timeout = 0.0): mixed
    {
        $this->acquire($timeout);

        return $callback();
    }
}
