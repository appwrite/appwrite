<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Projects;

use Appwrite\Locking\Lock;
use Appwrite\Platform\Modules\Projects\Http\Stages\Update;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\AllowMockObjectsWithoutExpectations;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Lock\Lock as UtopiaLock;
use Utopia\Telemetry\Adapter\None as NoTelemetry;

#[AllowMockObjectsWithoutExpectations]
final class StageUpdateTest extends TestCase
{
    private const string PROJECT = 'stagesProject';

    private const string COMPLETED_AT = '2026-12-15T08:00:00.000+00:00';

    private Document $project;

    private int $writes = 0;

    /**
     * Runs while the skip waits for the onboarding lock, as the api shutdown hook would.
     */
    private ?\Closure $whileWaiting = null;

    private ?string $lockKey = null;

    private ?Document $responded = null;

    protected function setUp(): void
    {
        Config::setParam('errors', require __DIR__ . '/../../../../../app/config/errors.php');
        Config::setParam('onboarding', require __DIR__ . '/../../../../../app/config/onboarding.php');

        $this->project = new Document([
            '$id' => self::PROJECT,
            '$sequence' => '7',
            'onboarding' => [],
        ]);
        $this->writes = 0;
        $this->whileWaiting = null;
        $this->lockKey = null;
        $this->responded = null;
    }

    public function testSkipKeepsAStageCompletedWhileItWaitedForTheLock(): void
    {
        $this->whileWaiting = fn () => $this->complete('app.request');

        $this->skip('app.request');

        $this->assertSame('lock:platform:7:onboarding', $this->lockKey);
        $this->assertSame(0, $this->writes);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $this->respondedStage()->getAttribute('status'));
        $this->assertSame(self::COMPLETED_AT, $this->respondedStage()->getAttribute('at'));
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $this->stored('app.request')['status'] ?? null);
    }

    public function testSkipKeepsOtherStagesCompletedWhileItWaitedForTheLock(): void
    {
        $this->whileWaiting = fn () => $this->complete('tablesDB.create');

        $this->skip('app.request');

        $this->assertSame(1, $this->writes);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $this->respondedStage()->getAttribute('status'));
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $this->stored('app.request')['status'] ?? null);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $this->stored('tablesDB.create')['status'] ?? null);
    }

    public function testSkipOfACompletedStageTakesNoLock(): void
    {
        $this->complete('app.request');

        $this->skip('app.request');

        $this->assertNull($this->lockKey);
        $this->assertSame(0, $this->writes);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $this->respondedStage()->getAttribute('status'));
    }

    private function skip(string $stageId): void
    {
        (new Update())->action(
            self::PROJECT,
            $stageId,
            true,
            $this->response(),
            $this->database(),
            null,
            new User(),
            APP_MODE_ADMIN,
            $this->lock(),
        );
    }

    private function complete(string $stageId): void
    {
        $byMethod = $this->project->getAttribute('onboarding', []);
        $byMethod[$stageId] = [
            'status' => ONBOARDING_STATUS_COMPLETED,
            'at' => self::COMPLETED_AT,
            'actorType' => ACTOR_TYPE_GUEST,
        ];
        $this->project->setAttribute('onboarding', $byMethod);
    }

    private function respondedStage(): Document
    {
        $this->assertNotNull($this->responded);

        return $this->responded;
    }

    /**
     * @return array<string, mixed>|null
     */
    private function stored(string $stageId): ?array
    {
        return $this->project->getAttribute('onboarding', [])[$stageId] ?? null;
    }

    private function database(): Database
    {
        $database = $this->createStub(Database::class);
        $database->method('getDocument')->willReturnCallback(
            fn (string $collection, string $id): Document => $collection === 'projects' && $id === self::PROJECT
                ? new Document($this->project->getArrayCopy())
                : new Document()
        );
        $database->method('updateDocument')->willReturnCallback(
            function (string $collection, string $id, Document $changes): Document {
                $this->writes++;
                foreach ($changes->getArrayCopy() as $key => $value) {
                    $this->project->setAttribute($key, $value);
                }

                return new Document($this->project->getArrayCopy());
            }
        );
        $database->method('skipFilters')->willReturnCallback(fn (callable $callback): mixed => $callback());

        return $database;
    }

    private function response(): Response
    {
        $response = $this->createStub(Response::class);
        $response->method('dynamic')->willReturnCallback(function (Document $document): void {
            $this->responded = $document;
        });

        return $response;
    }

    private function lock(): Lock
    {
        return new Lock(
            function (string $key, int $ttl, \Closure $callback): mixed {
                $this->lockKey = $key;

                return $callback(new WaitingLock($this->whileWaiting));
            },
            new NoTelemetry(),
            $this->project,
        );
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
