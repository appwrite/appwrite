<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Extend\Exception;
use Appwrite\Network\Https;
use Appwrite\Vcs\Factory;
use Appwrite\Vcs\RepositoryWebhooks;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Network\Environment;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\VCS\Adapter\Git;

final class RepositoryWebhooksTest extends TestCase
{
    use Environment;

    public function testSkipsWhenAdapterHasNoWebhookScopes(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->createMock(Database::class);
        $db->expects($this->never())->method('count');

        $installation = new Document(['$sequence' => 1, 'provider' => 'github']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    public function testPrefersInstallationScopeOverRepository(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION, Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->createMock(Database::class);
        $db->expects($this->never())->method('count');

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

        $db = $this->createMock(Database::class);
        $db->expects($this->once())->method('count')->willReturn(1);

        $installation = new Document(['$sequence' => 1, 'provider' => 'gitea']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    /**
     * @param array<string, string> $variables
     */
    #[DataProvider('forcedHttpsCases')]
    public function testWebhookUrlWithoutEndpointFollowsForcedHttps(array $variables, string $url): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->once())
            ->method('createWebhook')
            ->with('owner', 'repo', $url, 'secret')
            ->willReturn(1);

        $db = $this->createMock(Database::class);
        $db->expects($this->once())->method('count')->willReturn(1);

        $installation = new Document(['$sequence' => 1, 'provider' => 'gitea']);

        $this->withEnvironment($variables, fn () => $this->ensure($adapter, $installation, $db, $this->factory('secret'), ''));
    }

    /**
     * @return array<string, array{array<string, string>, string}>
     */
    public static function forcedHttpsCases(): array
    {
        return [
            'unset' => [[], 'http://localhost/v1/vcs/gitea/events'],
            'disabled' => [[Https::VARIABLE_FORCE => Https::DISABLED], 'http://localhost/v1/vcs/gitea/events'],
            'enabled' => [[Https::VARIABLE_FORCE => Https::ENABLED], 'https://localhost/v1/vcs/gitea/events'],
        ];
    }

    public function testSkipsWhenRepositoryAlreadyConnected(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->createMock(Database::class);
        $db->expects($this->once())->method('count')->willReturn(2);

        $installation = new Document(['$sequence' => 1, 'provider' => 'gitea']);

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    public function testAdapterFailureIsWrapped(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->once())
            ->method('createWebhook')
            ->willThrowException(new \RuntimeException('provider unreachable'));

        $db = $this->createMock(Database::class);
        $db->expects($this->once())->method('count')->willReturn(1);

        $installation = new Document(['$sequence' => 1, 'provider' => 'gitea']);

        $this->expectException(Exception::class);
        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    public function testMissingProviderThrows(): void
    {
        $adapter = $this->createMock(Git::class);
        $adapter->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $adapter->expects($this->never())->method('createWebhook');

        $db = $this->createMock(Database::class);
        $db->expects($this->once())->method('count')->willReturn(1);

        $installation = new Document(['$id' => 'installation1', '$sequence' => 1]);

        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Missing VCS provider');

        $this->ensure($adapter, $installation, $db, $this->factory('secret'));
    }

    protected function ensure(Git $adapter, Document $installation, Database $db, Factory $vcsFactory, string $endpoint = 'https://example.com'): void
    {
        \putenv('_APP_VCS_WEBHOOK_URL=' . $endpoint);

        try {
            (new RepositoryWebhooks($vcsFactory))->ensure($adapter, $installation, $db, 'repo-1', 'owner', 'repo');
        } finally {
            \putenv('_APP_VCS_WEBHOOK_URL');
        }
    }

    protected function factory(string $secret): Factory
    {
        $factory = $this->createStub(Factory::class);
        $factory->method('getWebhookSecret')->willReturn($secret);

        return $factory;
    }
}
