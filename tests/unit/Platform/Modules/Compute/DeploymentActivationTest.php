<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Compute;

use Appwrite\Event\Event;
use Appwrite\Platform\Modules\Functions\Http\Functions\Deployment\Update as FunctionDeploymentUpdate;
use Appwrite\Platform\Modules\Sites\Http\Sites\Deployment\Update as SiteDeploymentUpdate;
use Appwrite\Utopia\Response;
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

    public function testActivatingASiteDeploymentClearsItsEnvironmentFirst(): void
    {
        $dbForProject = $this->project('sites', 'site1', ['DATABASE_URL' => 'postgres://preview']);

        try {
            (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class));
            $this->fail('The site update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['deployments', 'sites'], \array_column($this->updates, 0), 'Production must never serve the preview branch\'s credentials');
        $this->assertSame('deployment1', $this->updates[0][1]);
        $this->assertSame(['environment' => []], $this->updates[0][2]);
    }

    public function testActivatingAFunctionDeploymentClearsItsEnvironmentFirst(): void
    {
        $dbForProject = $this->project('functions', 'function1', ['DATABASE_URL' => 'postgres://preview']);

        try {
            (new FunctionDeploymentUpdate())->action('function1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class));
            $this->fail('The function update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['deployments', 'functions'], \array_column($this->updates, 0));
        $this->assertSame(['environment' => []], $this->updates[0][2]);
    }

    public function testActivatingADeploymentWithoutAnEnvironmentLeavesItUntouched(): void
    {
        $dbForProject = $this->project('sites', 'site1', []);

        try {
            (new SiteDeploymentUpdate())->action('site1', 'deployment1', new Document(['$id' => 'project1']), $this->createStub(Response::class), $dbForProject, $this->createStub(Event::class), $this->createStub(Database::class), $this->createStub(Authorization::class), $this->createStub(Bus::class));
            $this->fail('The site update was expected to run');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::ACTIVATED, $error->getMessage());
        }

        $this->assertSame(['sites'], \array_column($this->updates, 0));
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
