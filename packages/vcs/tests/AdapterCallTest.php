<?php

declare(strict_types=1);

namespace Utopia\VCS\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Adapter\Git\Bitbucket;
use Utopia\VCS\Adapter\Git\Gitea;
use Utopia\VCS\Adapter\Git\GitLab;
use Utopia\VCS\Adapter\Git\Gogs;
use Utopia\VCS\Exception\RepositoryNotFound;

/**
 * Drives Adapter::call() against a local `php -S` server.
 */
final class AdapterCallTest extends TestCase
{
    /** @var resource|null */
    private $server;

    private string $endpoint = '';

    private function serve(string $router): void
    {
        $socket = stream_socket_server('tcp://127.0.0.1:0');
        if ($socket === false) {
            $this->markTestSkipped('No free local port');
        }
        $address = (string) stream_socket_get_name($socket, false);
        fclose($socket);

        $this->endpoint = 'http://' . $address;
        $server = proc_open(
            [PHP_BINARY, '-S', $address, __DIR__ . '/Fixtures/' . $router],
            [1 => ['file', '/dev/null', 'w'], 2 => ['file', '/dev/null', 'w']],
            $pipes,
        );
        $this->server = \is_resource($server) ? $server : null;

        $port = (int) substr($address, (int) strrpos($address, ':') + 1);
        for ($attempt = 0; $attempt < 50; $attempt++) {
            $connection = @fsockopen('127.0.0.1', $port);
            if ($connection !== false) {
                fclose($connection);

                return;
            }
            usleep(100_000);
        }

        $this->fail('The local server did not start');
    }

    protected function tearDown(): void
    {
        if (\is_resource($this->server)) {
            proc_terminate($this->server);
            proc_close($this->server);
        }
    }

    public function testServerErrorDoesNotWriteRequestParamsToOutput(): void
    {
        $this->serve('server-error.php');
        $adapter = new ProviderGitea(new Cache(new None()));
        $adapter->setEndpoint($this->endpoint);

        $this->expectOutputString('');

        $response = $adapter->request('POST', '/repos/owner/repository/hooks', [
            'config' => ['url' => 'https://example.com/hook', 'secret' => 'webhook-secret'],
        ]);

        $this->assertIsArray($response['headers']);
        $this->assertSame(500, $response['headers']['status-code']);
        $this->assertSame(['message' => 'Internal Server Error'], $response['body']);
    }

    public function testRequestNamesClientAsUserAgent(): void
    {
        $this->serve('server-echo.php');
        $adapter = new ProviderGitea(new Cache(new None()));
        $adapter->setEndpoint($this->endpoint);

        $response = $adapter->request('GET', '/user', []);

        $this->assertIsArray($response['body']);
        $this->assertSame(ProviderGitea::USER_AGENT, $response['body']['user-agent'] ?? null);
    }

    public function testBitbucketRequestSkipsXsrfCheck(): void
    {
        $this->serve('server-echo.php');
        $adapter = new ProviderBitbucket(new Cache(new None()));
        $adapter->setEndpoint($this->endpoint);

        $response = $adapter->request('POST', '/repositories/owner/repository/hooks', [
            'url' => 'https://example.com/hook',
        ]);

        $this->assertIsArray($response['body']);
        $this->assertSame('no-check', $response['body']['x-atlassian-token'] ?? null);
        $this->assertSame('application/json', $response['body']['content-type'] ?? null);
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function providers(): \Iterator
    {
        yield 'github' => ['github'];
        yield 'gitlab' => ['gitlab'];
        yield 'gitea' => ['gitea'];
        yield 'gogs' => ['gogs'];
        yield 'bitbucket' => ['bitbucket'];
    }

    #[DataProvider('providers')]
    public function testGetCommitReportsAMissingCommitAsNotFound(string $provider): void
    {
        $this->serve('server-not-found.php');
        $adapter = $this->adapter($provider);

        $this->expectException(RepositoryNotFound::class);

        $adapter->getCommit('owner', 'repository', 'abc1234');
    }

    public function testGetCommitReportsGitHubUnprocessableCommitAsNotFound(): void
    {
        $this->serve('server-unprocessable.php');
        $adapter = $this->adapter('github');

        $this->expectException(RepositoryNotFound::class);

        $adapter->getCommit('owner', 'repository', 'abc1234');
    }

    #[DataProvider('providers')]
    public function testGetCommitKeepsAProviderFailureApartFromNotFound(string $provider): void
    {
        $this->serve('server-error.php');
        $adapter = $this->adapter($provider);
        $error = null;

        try {
            $adapter->getCommit('owner', 'repository', 'abc1234');
        } catch (\Exception $caught) {
            $error = $caught;
        }

        $this->assertInstanceOf(\Exception::class, $error, 'A provider failure must throw.');
        $this->assertNotInstanceOf(RepositoryNotFound::class, $error, 'A provider failure must not read as a missing commit.');
        $this->assertSame(500, $error->getCode());
    }

    private function adapter(string $provider): Git
    {
        $cache = new Cache(new None());
        $adapter = match ($provider) {
            'github' => new ProviderGitHub($cache),
            'gitlab' => new GitLab($cache),
            'gitea' => new Gitea($cache),
            'gogs' => new Gogs($cache),
            'bitbucket' => new Bitbucket($cache),
            default => throw new \InvalidArgumentException('Unknown provider: ' . $provider),
        };
        $adapter->setEndpoint($this->endpoint);

        if (!$adapter instanceof ProviderGitHub) {
            $adapter->initializeVariables('', '', accessToken: 'token');
        }

        return $adapter;
    }
}
