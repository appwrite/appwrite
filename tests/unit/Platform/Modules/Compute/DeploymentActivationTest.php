<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Compute;

use Appwrite\Event\Event;
use Appwrite\Platform\Modules\Functions\Http\Functions\Deployment\Update as FunctionDeploymentUpdate;
use Appwrite\Platform\Modules\Sites\Http\Sites\Deployment\Update as SiteDeploymentUpdate;
use Appwrite\Utopia\Response;
use Executor\Executor;
use PHPUnit\Framework\TestCase;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

final class DeploymentActivationTest extends TestCase
{
    private const string ACTIVATED = 'activated';

    /** @var list<array{string, string, array<string, mixed>}> */
    private array $updates = [];

    public function testActivatingASiteDeploymentClearsItsEnvironmentAndDropsTheWarmRuntime(): void
    {
        $dbForProject = $this->project('sites', 'site1', ['DATABASE_URL' => 'postgres://preview']);
        $executor = $this->expectRuntimeDeletion();

        try {
            (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
            $this->fail('The site update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['deployments', 'sites'], \array_column($this->updates, 0), 'Production must never serve the preview branch\'s credentials');
        $this->assertSame('deployment1', $this->updates[0][1]);
        $this->assertSame(['environment' => []], $this->updates[0][2]);
    }

    public function testActivatingAFunctionDeploymentClearsItsEnvironmentAndDropsTheWarmRuntime(): void
    {
        $dbForProject = $this->project('functions', 'function1', ['DATABASE_URL' => 'postgres://preview']);
        $executor = $this->expectRuntimeDeletion();

        try {
            (new FunctionDeploymentUpdate())->action('function1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
            $this->fail('The function update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['deployments', 'functions'], \array_column($this->updates, 0));
        $this->assertSame(['environment' => []], $this->updates[0][2]);
    }

    public function testActivatingADeploymentWithoutAnEnvironmentLeavesItAndItsRuntimeUntouched(): void
    {
        $dbForProject = $this->project('sites', 'site1', []);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->never())->method('deleteRuntime');

        try {
            (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class), $executor);
            $this->fail('The site update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['sites'], \array_column($this->updates, 0));
    }

    private function expectRuntimeDeletion(): Executor
    {
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->once())
            ->method('deleteRuntime')
            ->with('project1', 'deployment1')
            ->willReturnCallback(function (): bool {
                $this->assertSame(['deployments'], \array_column($this->updates, 0), 'The warm runtime must be dropped after the environment is cleared, or a cold start could reload the preview credentials');

                return true;
            });

        return $executor;
    }

    /**
     * @param array<string, string> $environment
     */
    private function project(string $resourceType, string $resourceId, array $environment): Database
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
            ]),
            default => new Document(['$id' => $id, '$sequence' => '1']),
        });
        $dbForProject->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $update): Document {
            $this->updates[] = [$collection, $id, $update->getArrayCopy()];

            if ($collection !== 'deployments') {
                throw new \RuntimeException(self::ACTIVATED);
            }

            return new Document(['$id' => $id, '$sequence' => '2', ...$update->getArrayCopy()]);
        });

        return $dbForProject;
    }
}
