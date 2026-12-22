<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Platform\Modules\Functions\Http\Deployments\Delete as FunctionDelete;
use Appwrite\Platform\Modules\Functions\Http\Deployments\Status\Update as FunctionCancel;
use Appwrite\Platform\Modules\Functions\Workers\Builds;
use Appwrite\Platform\Modules\Sites\Http\Deployments\Delete as SiteDelete;
use Appwrite\Platform\Modules\Sites\Http\Deployments\Status\Update as SiteCancel;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Database\UnconfirmedSQLite;
use Tests\Unit\Event\MockPublisher;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Queue\Queue;

/**
 * A commit whose result is unknown: the deployment is read again, and the request or job goes on from what is stored.
 */
final class UnconfirmedCommitTest extends TestCase
{
    private const string DELETES_QUEUE = 'v1-deletes';

    private const string CANCELED = 'Build has been canceled.';

    private UnconfirmedSQLite $adapter;

    private Database $database;

    protected function setUp(): void
    {
        $this->adapter = UnconfirmedSQLite::memory();
        $this->database = $this->adapter->database('deployments');

        $permissions = [Permission::create(Role::any()), Permission::read(Role::any()), Permission::update(Role::any()), Permission::delete(Role::any())];
        foreach (['functions', 'sites'] as $resources) {
            $this->database->createCollection(Collection::create(
                id: $resources,
                attributes: [Attribute::string('deploymentId', size: 64), Attribute::string('latestDeploymentId', size: 64)],
                permissions: $permissions,
            ));
            $this->database->createDocument($resources, new Document(['$id' => 'resource', 'deploymentId' => '', 'latestDeploymentId' => '']));
        }
        $this->database->createCollection(Collection::create(
            id: 'deployments',
            attributes: [
                Attribute::string('resourceId', size: 64),
                Attribute::string('resourceType', size: 64),
                Attribute::string('status', size: 16),
                Attribute::string('buildLogs', size: 10000),
                Attribute::datetime('buildStartedAt'),
                Attribute::datetime('buildEndedAt'),
                Attribute::integer('buildDuration'),
            ],
            permissions: $permissions,
        ));
    }

    /**
     * @return array<string, array{string, bool}>
     */
    public static function commits(): array
    {
        return [
            'function, stored' => ['functions', true],
            'function, not stored' => ['functions', false],
            'site, stored' => ['sites', true],
            'site, not stored' => ['sites', false],
        ];
    }

    #[DataProvider('commits')]
    public function testADeleteEndsWithTheDeploymentGoneAndItsCleanupQueued(string $type, bool $stored): void
    {
        $this->deployment($type, 'ready');
        $publisher = new MockPublisher();
        $response = $this->createMock(Response::class);
        $response->expects($this->once())->method('noContent');

        $this->adapter->leaveNextCommitUnconfirmed($stored);
        ($type === 'functions' ? new FunctionDelete() : new SiteDelete())->action(
            'resource',
            'deployment',
            $response,
            $this->database,
            new DeletePublisher($publisher, new Queue(self::DELETES_QUEUE)),
            $this->createStub(Event::class),
            $this->createStub(Deployments::class),
            new Document(['$id' => 'project', '$sequence' => '1']),
            $this->database,
            $this->createStub(VcsFactory::class),
            [],
            $this->database->getAuthorization(),
        );

        $this->assertTrue($this->database->getDocument('deployments', 'deployment')->isEmpty());
        $this->assertSame(1, $publisher->getQueueSize(new Queue(self::DELETES_QUEUE)));
    }

    #[DataProvider('commits')]
    public function testACancelEndsWithTheDeploymentCanceled(string $type, bool $stored): void
    {
        $this->deployment($type, 'building');
        $response = $this->createMock(Response::class);
        $response->expects($this->once())->method('dynamic');

        $this->adapter->leaveNextCommitUnconfirmed($stored);
        ($type === 'functions' ? new FunctionCancel() : new SiteCancel())->action(
            'resource',
            'deployment',
            $response,
            $this->database,
            $this->createStub(Event::class),
            $this->createStub(Deployments::class),
            static fn (string $key, int $ttl, callable $callback, float $timeout): mixed => $callback(),
            new Document(['$id' => 'project', '$sequence' => '1']),
            $this->database,
            $this->createStub(VcsFactory::class),
            [],
            $this->database->getAuthorization(),
        );

        $this->assertCanceledOnce();
        $this->assertSame('canceled', $this->database->getDocument('deployments', 'deployment')->getAttribute('status'));
    }

    #[DataProvider('commits')]
    public function testACanceledBuildLogsItsEndOnce(string $type, bool $stored): void
    {
        $this->deployment($type, 'canceled');
        $realtime = $this->createMock(Realtime::class);
        $realtime->expects($this->once())->method('setPayload')->willReturnSelf();
        $realtime->expects($this->once())->method('trigger');

        $this->adapter->leaveNextCommitUnconfirmed($stored);
        (new \ReflectionMethod(Builds::class, 'finalizeCanceledDeployment'))->invoke(
            (new \ReflectionClass(Builds::class))->newInstanceWithoutConstructor(),
            'deployment',
            $this->database,
            $realtime,
        );

        $this->assertCanceledOnce();
    }

    private function deployment(string $type, string $status): void
    {
        $this->database->createDocument('deployments', new Document([
            '$id' => 'deployment',
            'resourceId' => 'resource',
            'resourceType' => $type,
            'status' => $status,
            'buildLogs' => "Building\n",
        ]));
    }

    private function assertCanceledOnce(): void
    {
        $logs = $this->database->getDocument('deployments', 'deployment')->getAttribute('buildLogs');

        $this->assertStringStartsWith("Building\n", $logs);
        $this->assertSame(1, \substr_count($logs, self::CANCELED));
    }
}
