<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Compute;

use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Platform\Modules\Functions\Http\Deployments\Duplicate\Create as FunctionDuplicate;
use Appwrite\Platform\Modules\Sites\Http\Deployments\Duplicate\Create as SiteDuplicate;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use PHPUnit\Framework\TestCase;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Storage\Device;

final class DeploymentDuplicateTest extends TestCase
{
    private const string QUEUED = 'queued';

    private ?Document $duplicate = null;

    public function testDuplicatingASiteDeploymentDropsItsEnvironment(): void
    {
        try {
            (new SiteDuplicate())->action(
                'site1',
                'deployment1',
                $this->createStub(Request::class),
                $this->createStub(Response::class),
                new Document(['$id' => 'project1']),
                $this->project('sites', 'site1'),
                $this->createStub(Database::class),
                $this->createStub(Event::class),
                $this->deployments(),
                900,
                $this->createStub(Device::class),
                $this->createStub(VcsFactory::class),
                $this->createStub(Authorization::class),
                $this->createStub(Bus::class),
                ['sitesDomain' => 'sites.localhost'],
            );
            $this->fail('The duplicate was expected to be queued');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::QUEUED, $error->getMessage());
        }

        $this->assertInstanceOf(Document::class, $this->duplicate);
        $this->assertNotSame('deployment1', $this->duplicate->getId());
        $this->assertSame([], $this->duplicate->getAttribute('environment'), 'A redeploy activates, so it must not carry the preview branch\'s credentials');
        $this->assertFalse($this->duplicate->getAttribute('runtimeDropPending'), 'A fresh deployment has no runtime of the source to drop');
    }

    public function testDuplicatingAFunctionDeploymentDropsItsEnvironment(): void
    {
        try {
            (new FunctionDuplicate())->action(
                'function1',
                'deployment1',
                '',
                $this->createStub(Response::class),
                $this->project('functions', 'function1'),
                $this->createStub(Database::class),
                $this->createStub(Event::class),
                $this->deployments(),
                900,
                $this->createStub(Device::class),
                $this->createStub(VcsFactory::class),
            );
            $this->fail('The duplicate was expected to be queued');
        } catch (\RuntimeException $error) {
            $this->assertSame(self::QUEUED, $error->getMessage());
        }

        $this->assertInstanceOf(Document::class, $this->duplicate);
        $this->assertSame([], $this->duplicate->getAttribute('environment'));
        $this->assertFalse($this->duplicate->getAttribute('runtimeDropPending'));
    }

    private function project(string $resourceType, string $resourceId): Database
    {
        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => match ($collection) {
            'deployments' => new Document([
                '$id' => $id,
                '$sequence' => '2',
                'resourceId' => $resourceId,
                'resourceType' => $resourceType,
                'sourcePath' => '',
                'installationId' => '',
                'providerRepositoryOwner' => 'appwrite',
                'providerRepositoryName' => 'templates',
                'providerBranch' => 'main',
                'environment' => ['DATABASE_URL' => 'postgres://preview'],
                'runtimeDropPending' => true,
            ]),
            default => new Document(['$id' => $id, '$sequence' => '1']),
        });

        return $dbForProject;
    }

    private function deployments(): Deployments
    {
        $deployments = $this->createStub(Deployments::class);
        $deployments->method('createFromRef')->willReturnCallback(function (Document $resource, Document $deployment): Document {
            $this->duplicate = $deployment;

            throw new \RuntimeException(self::QUEUED);
        });

        return $deployments;
    }
}
