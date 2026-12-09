<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Compute;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Functions\Http\Functions\Deployment\Update as FunctionDeploymentUpdate;
use Appwrite\Platform\Modules\Sites\Http\Sites\Deployment\Update as SiteDeploymentUpdate;
use Appwrite\Utopia\Response;
use Executor\Exception as ExecutorException;
use Executor\Executor;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;
use Utopia\Database\Validator\Authorization;

final class DeploymentActivationTest extends TestCase
{
    private const string ACTIVATED = 'activated';

    private const string UNAVAILABLE = 'executor unavailable';

    private const array PREVIEW = ['DATABASE_URL' => 'postgres://preview'];

    private const array CLEARED = ['environment' => [], 'runtimeDropPending' => true];

    private const array RELEASED = ['runtimeDropPending' => false];

    /** @var list<array{string, string, array<string, mixed>}> */
    private array $updates = [];

    private bool $restorable = true;

    public function testActivatingASiteDeploymentClearsItsEnvironmentAndDropsTheWarmRuntime(): void
    {
        $dbForProject = $this->project('sites', 'site1', self::PREVIEW);
        $executor = $this->expectRuntimeDeletion();

        try {
            (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
            $this->fail('The site update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['deployments', 'deployments', 'sites'], \array_column($this->updates, 0), 'Production must never serve the preview branch\'s credentials');
        $this->assertSame('deployment1', $this->updates[0][1]);
        $this->assertSame(self::CLEARED, $this->updates[0][2]);
        $this->assertSame(self::RELEASED, $this->updates[1][2], 'A dropped runtime leaves nothing for the next activation to drop');
    }

    public function testActivatingAFunctionDeploymentClearsItsEnvironmentAndDropsTheWarmRuntime(): void
    {
        $dbForProject = $this->project('functions', 'function1', self::PREVIEW);
        $executor = $this->expectRuntimeDeletion();

        try {
            (new FunctionDeploymentUpdate())->action('function1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
            $this->fail('The function update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['deployments', 'deployments', 'functions'], \array_column($this->updates, 0));
        $this->assertSame(self::CLEARED, $this->updates[0][2]);
        $this->assertSame(self::RELEASED, $this->updates[1][2]);
    }

    /**
     * @return \Iterator<string, array{string, string, string}>
     */
    public static function resources(): \Iterator
    {
        yield 'site' => [SiteDeploymentUpdate::class, 'sites', 'site1'];
        yield 'function' => [FunctionDeploymentUpdate::class, 'functions', 'function1'];
    }

    /**
     * @param class-string<SiteDeploymentUpdate|FunctionDeploymentUpdate> $endpoint
     */
    #[DataProvider('resources')]
    public function testActivatingADeploymentWithoutPreviewStateNeverCallsTheExecutor(string $endpoint, string $resourceType, string $resourceId): void
    {
        $dbForProject = $this->project($resourceType, $resourceId, []);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->never())->method($this->anything());

        $this->assertActivated(fn () => $this->activate($endpoint, $resourceId, $dbForProject, $executor));

        $this->assertSame([$resourceType], \array_column($this->updates, 0), 'A plain deployment activates as it always did');
    }

    /**
     * @param class-string<SiteDeploymentUpdate|FunctionDeploymentUpdate> $endpoint
     */
    #[DataProvider('resources')]
    public function testActivatingADeploymentWithoutPreviewStateSucceedsWhileTheExecutorIsDown(string $endpoint, string $resourceType, string $resourceId): void
    {
        $dbForProject = $this->project($resourceType, $resourceId, []);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willThrowException(new ExecutorException(self::UNAVAILABLE, 503));

        $this->assertActivated(fn () => $this->activate($endpoint, $resourceId, $dbForProject, $executor));

        $this->assertSame([$resourceType], \array_column($this->updates, 0));
    }

    /**
     * @param class-string<SiteDeploymentUpdate|FunctionDeploymentUpdate> $endpoint
     */
    #[DataProvider('resources')]
    public function testActivatingAMarkedDeploymentDropsItsRuntimeAndReleasesTheMarkBeforeSwitchingThePointer(string $endpoint, string $resourceType, string $resourceId): void
    {
        $dbForProject = $this->project($resourceType, $resourceId, [], pending: true);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->once())
            ->method('deleteRuntime')
            ->with('project1', 'deployment1')
            ->willReturnCallback(function (): bool {
                $this->assertSame([], $this->updates, 'The runtime must be dropped before the mark is released or the pointer switches');

                return true;
            });

        $this->assertActivated(fn () => $this->activate($endpoint, $resourceId, $dbForProject, $executor));

        $this->assertSame(['deployments', $resourceType], \array_column($this->updates, 0), 'A runtime emptied of its environment may still hold the preview credentials');
        $this->assertSame(self::RELEASED, $this->updates[0][2]);
    }

    /**
     * @param class-string<SiteDeploymentUpdate|FunctionDeploymentUpdate> $endpoint
     */
    #[DataProvider('resources')]
    public function testAFailedRuntimeDeletionOfAMarkedDeploymentLeavesTheResourceOnItsCurrentDeployment(string $endpoint, string $resourceType, string $resourceId): void
    {
        $dbForProject = $this->project($resourceType, $resourceId, [], pending: true);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willThrowException(new ExecutorException(self::UNAVAILABLE, 503));

        $this->assertExecutorFailure(fn () => $this->activate($endpoint, $resourceId, $dbForProject, $executor));

        $this->assertSame([], $this->updates, 'The mark stays and the pointer never switches to a deployment whose runtime was not dropped');
    }

    public function testAFailedRuntimeDeletionBeforeTheClearLeavesTheSiteOnItsCurrentDeployment(): void
    {
        $dbForProject = $this->project('sites', 'site1', self::PREVIEW);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willThrowException(new ExecutorException(self::UNAVAILABLE, 503));

        $this->assertExecutorFailure(fn () => (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor));

        $this->assertSame([], $this->updates, 'Nothing may change, so a retry repeats the whole sequence');
    }

    public function testAFailedRuntimeDeletionAfterTheClearRestoresTheEnvironmentAndLeavesTheFunctionOnItsCurrentDeployment(): void
    {
        $dbForProject = $this->project('functions', 'function1', self::PREVIEW);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnOnConsecutiveCalls(true, $this->throwException(new ExecutorException(self::UNAVAILABLE, 503)));

        $this->assertExecutorFailure(fn () => (new FunctionDeploymentUpdate())->action('function1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor));

        $this->assertSame(['deployments', 'deployments'], \array_column($this->updates, 0), 'The function must not go live while a runtime may still hold the preview credentials');
        $this->assertSame(self::CLEARED, $this->updates[0][2]);
        $this->assertSame(['environment' => self::PREVIEW, 'runtimeDropPending' => false], $this->updates[1][2], 'A retry must still see the environment, or it skips dropping the runtime');
    }

    public function testAFailedRestoreAfterAFailedRuntimeDeletionRefusesActivationWithAnExplicitError(): void
    {
        $this->restorable = false;
        $dbForProject = $this->project('sites', 'site1', self::PREVIEW);
        $executor = $this->createStub(Executor::class);
        $executor->method('deleteRuntime')->willReturnOnConsecutiveCalls(true, $this->throwException(new ExecutorException(self::UNAVAILABLE, 503)));

        try {
            (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
            $this->fail('Activation must fail when the environment was removed and could not be restored');
        } catch (Exception $error) {
            $this->assertSame(Exception::DEPLOYMENT_ENVIRONMENT_REMOVED, $error->getType());
            $this->assertSame(500, $error->getCode());
            $this->assertStringContainsString('Redeploy from its git branch', $error->getMessage());
        }

        $this->assertSame(['deployments', 'deployments'], \array_column($this->updates, 0), 'The site must not go live while a runtime may still hold the preview credentials');
        $this->assertSame(self::CLEARED, $this->updates[0][2], 'The mark stored with the clear makes the next activation drop the runtime');
    }

    /**
     * @param class-string<SiteDeploymentUpdate|FunctionDeploymentUpdate> $endpoint
     */
    private function activate(string $endpoint, string $resourceId, Database $dbForProject, Executor $executor): void
    {
        (new $endpoint())->action($resourceId, 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
    }

    private function assertActivated(callable $activate): void
    {
        try {
            $activate();
            $this->fail('The update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }
    }

    private function assertExecutorFailure(callable $activate): void
    {
        try {
            $activate();
            $this->fail('The executor failure was expected to propagate');
        } catch (ExecutorException $error) {
            $this->assertSame(self::UNAVAILABLE, $error->getMessage());
        }
    }

    private function expectRuntimeDeletion(): Executor
    {
        $executor = $this->createMock(Executor::class);
        $expected = [[], ['deployments']];
        $executor->expects($this->exactly(2))
            ->method('deleteRuntime')
            ->with('project1', 'deployment1')
            ->willReturnCallback(function () use (&$expected): bool {
                $this->assertSame(\array_shift($expected), \array_column($this->updates, 0), 'The warm runtime must be dropped before the environment is cleared and again after, or a runtime started in between keeps the preview credentials');

                return true;
            });

        return $executor;
    }

    /**
     * @param array<string, string> $environment
     */
    private function project(string $resourceType, string $resourceId, array $environment, bool $pending = false): Database
    {
        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => match ($collection) {
            'deployments' => new Document([
                '$id' => $id,
                '$sequence' => '2',
                'resourceId' => $resourceId,
                'resourceType' => $resourceType,
                'status' => 'ready',
                'environment' => $environment,
                'runtimeDropPending' => $pending,
            ]),
            default => new Document(['$id' => $id, '$sequence' => '1']),
        });
        $dbForProject->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $update): Document {
            $this->updates[] = [$collection, $id, $update->getArrayCopy()];

            if (! $this->restorable && $collection === 'deployments' && ($update->getAttribute('environment') ?? []) !== []) {
                throw new DatabaseException('database unavailable');
            }

            if ($collection !== 'deployments') {
                throw new \RuntimeException(self::ACTIVATED);
            }

            return new Document(['$id' => $id, '$sequence' => '2', ...$update->getArrayCopy()]);
        });

        return $dbForProject;
    }
}
