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
use Utopia\VCS\Adapter\Git\GitHub;
use Utopia\VCS\Adapter\Git\GitLab;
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
     * @return iterable<string, array{class-string<Git>, string, non-empty-string}>
     */
    public static function provideRepositoryIds(): iterable
    {
        foreach ([GitHub::class => '/repositories', GitLab::class => '/projects', Gitea::class => '/repositories'] as $adapter => $path) {
            yield "{$adapter} number" => [$adapter, '42', "{$path}/42"];
            yield "{$adapter} slash" => [$adapter, '42/app', "{$path}/42%2Fapp"];
            yield "{$adapter} space" => [$adapter, 'a b', "{$path}/a%20b"];
        }
        yield 'Bitbucket' => [Bitbucket::class, 'team/app', '/repositories/team/app'];
        yield 'Bitbucket encoded slash' => [Bitbucket::class, 'team%2Fapp', '/repositories/team/app'];
    }

    /**
     * @param class-string<Git> $class
     * @param non-empty-string $path
     */
    #[DataProvider('provideRepositoryIds')]
    public function testRepositoryIdIsEncodedInPath(string $class, string $id, string $path): void
    {
        $this->serve('server-path.php');

        $this->assertStringEndsWith($path, $this->adapter($class)->getRepositoryName($id));
    }

    /**
     * @return iterable<string, array{class-string<Git>, string}>
     */
    public static function provideUnknownRepositoryIds(): iterable
    {
        foreach ([GitHub::class, GitLab::class, Gitea::class, Bitbucket::class] as $adapter) {
            yield "{$adapter} ''" => [$adapter, ''];
        }
        foreach (['team', 'team/', '/app', 'team/app/src'] as $id) {
            yield "Bitbucket '{$id}'" => [Bitbucket::class, $id];
        }
    }

    /**
     * @param class-string<Git> $class
     */
    #[DataProvider('provideUnknownRepositoryIds')]
    public function testRepositoryIdWithoutNameIsNotFound(string $class, string $id): void
    {
        $this->serve('server-path.php');

        $this->expectException(RepositoryNotFound::class);
        $this->adapter($class)->getRepositoryName($id);
    }

    /**
     * @return iterable<string, array{class-string<Git>}>
     */
    public static function provideAdaptersWithPlainContent(): iterable
    {
        yield 'GitHub' => [GitHub::class];
        yield 'Gitea' => [Gitea::class];
    }

    /**
     * @param class-string<Git> $class
     */
    #[DataProvider('provideAdaptersWithPlainContent')]
    public function testFilePathIsEncodedInPath(string $class): void
    {
        $this->serve('server-path.php');

        $file = $this->adapter($class)->getRepositoryContent('team', 'app', 'src/a b#1.php');

        $this->assertIsString($file['content']);
        $this->assertStringEndsWith('/repos/team/app/contents/src/a%20b%231.php', $file['content']);
    }

    /**
     * @param class-string<Git> $class
     */
    #[DataProvider('provideAdaptersWithPlainContent')]
    public function testReferenceIsEncodedInPath(string $class): void
    {
        $this->serve('server-path.php');

        $commit = $this->adapter($class)->getCommit('team', 'app', 'feature/a b#1');

        $this->assertIsString($commit['commitHash']);
        $this->assertStringEndsWith('/commits/feature/a%20b%231', $commit['commitHash']);
    }

    /**
     * @param class-string<Git> $class
     */
    private function adapter(string $class): Git
    {
        $adapter = new $class(new Cache(new None()));
        foreach (['endpoint' => $this->endpoint, 'accessToken' => 'token'] as $property => $value) {
            new \ReflectionProperty($adapter, $property)->setValue($adapter, $value);
        }

        return $adapter;
    }
}
