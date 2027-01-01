<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Extend\Exception;
use Appwrite\Vcs\Factory;
use Appwrite\Vcs\RepositoryWebhooks;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\VCS\Adapter\Git;

final class RepositoryWebhooksTest extends TestCase
{
    public function testSkipsWhenAdapterHasNoWebhookScopes(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->createMock(Database::class);
        $db->expects($this->never())->method('findOne');

        $installation = new Document(['$sequence' => 1, 'provider' => 'github']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    public function testPrefersInstallationScopeOverRepository(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION, Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->createMock(Database::class);
        $db->expects($this->never())->method('findOne');

        $installation = new Document(['$sequence' => 1, 'provider' => 'github']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    public function testCreatesWebhookWhenNoExistingConnection(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->once())
            ->method('createWebhook')
            ->with('owner', 'repo', 'https://example.com/v1/vcs/gitea/events', 'secret')
            ->willReturn(1);

        $db = $this->database();

        $installation = new Document(['$sequence' => 1, 'provider' => 'gitea']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    public function testTwoLinksCreateOneWebhook(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->once())->method('createWebhook')->willReturn(1);

        $db = $this->database();
        $installation = new Document(['$sequence' => '1', 'provider' => 'gitea']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'), $this->repository('z'));
        $this->ensure($adapter, $installation, $db, $this->factory('secret'), $this->repository('a'));
        $this->assertSame(2, $db->getAuthorization()->skip(fn () => $db->count('repositories')));
        $this->assertSame(0, $db->getAuthorization()->skip(fn () => $db->count('vcsCommentLocks')));
    }

    public function testAdapterFailureIsWrapped(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->once())
            ->method('createWebhook')
            ->willThrowException(new \RuntimeException('provider unreachable'));

        $db = $this->database();

        $installation = new Document(['$sequence' => 1, 'provider' => 'gitea']);

        try {
            $this->ensure($adapter, $installation, $db, $this->factory('secret'));
            $this->fail('The failed webhook must prevent linking');
        } catch (Exception $error) {
            $this->assertSame(Exception::GENERAL_PROVIDER_FAILURE, $error->getType());
        }
        $this->assertSame(0, $db->count('repositories'));
        $this->assertSame(0, $db->count('vcsCommentLocks'));
        $retry = $this->createMock(Git::class);
        $retry->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $retry->expects($this->once())->method('createWebhook')->willReturn(1);
        $this->ensure($retry, $installation, $db, $this->factory('secret'), $this->repository('second'));
    }

    public function testMissingProviderThrows(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->database();

        $installation = new Document(['$id' => 'installation1', '$sequence' => 1]);

        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Missing VCS provider');

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    private function database(): Database
    {
        $db = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('webhooks')
            ->setAuthorization(new Authorization());
        $db->getAuthorization()->disable();
        $db->create();
        $db->createCollection(Collection::create(id: 'vcsCommentLocks'));
        $db->createCollection(Collection::create(id: 'repositories', attributes: [
            Attribute::string('installationInternalId', 255),
            Attribute::string('providerRepositoryId', 255),
        ]));

        return $db;
    }

    protected function ensure(Git $adapter, Document $installation, Database $db, Factory $vcsFactory, ?Document $repository = null): void
    {
        \putenv('_APP_VCS_WEBHOOK_URL=https://example.com');

        try {
            (new RepositoryWebhooks($vcsFactory))->link($adapter, $installation, $db, $repository ?? $this->repository('first'), 'owner', 'repo');
        } finally {
            \putenv('_APP_VCS_WEBHOOK_URL');
        }
    }

    protected function repository(string $id): Document
    {
        return new Document(['$id' => $id, 'installationInternalId' => '1', 'providerRepositoryId' => 'repo-1']);
    }

    protected function factory(string $secret): Factory
    {
        $factory = $this->createStub(Factory::class);
        $factory->method('getWebhookSecret')->willReturn($secret);

        return $factory;
    }
}
