<?php

declare(strict_types=1);

namespace Tests\Unit\Init\Resources;

use Appwrite\Network\Validator\DeploymentHostname;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\DI\Container;

final class DeploymentHostnameResourceTest extends TestCase
{
    private string|false $domain;

    private string|false $migrationHost;

    protected function setUp(): void
    {
        $this->domain = \getenv('_APP_DOMAIN');
        $this->migrationHost = \getenv('_APP_MIGRATION_HOST');
        \putenv('_APP_DOMAIN=cloud.example.com');
        \putenv('_APP_MIGRATION_HOST=appwrite');
    }

    protected function tearDown(): void
    {
        \putenv($this->domain === false ? '_APP_DOMAIN' : '_APP_DOMAIN=' . $this->domain);
        \putenv($this->migrationHost === false ? '_APP_MIGRATION_HOST' : '_APP_MIGRATION_HOST=' . $this->migrationHost);
    }

    /**
     * @return iterable<string, array{string, bool}>
     */
    public static function endpoints(): iterable
    {
        yield 'domain' => ['https://cloud.example.com/v1', true];
        yield 'subdomain' => ['https://fra.cloud.example.com/v1', true];
        yield 'migration host' => ['http://appwrite/v1', false];
        yield 'migration host with port' => ['http://appwrite:80/v1', false];
        yield 'uppercase migration host' => ['http://APPWRITE/v1', false];
        yield 'migration host behind user info' => ['http://cloud.example.com@appwrite/v1', false];
        yield 'migration host with a path of its own' => ['http://appwrite:80/v1/users?', false];
    }

    /**
     * The process-wide resource trusts the internal migration host for the worker. A request must not
     * inherit that, or a caller could point a migration at the internal network.
     */
    #[DataProvider('endpoints')]
    public function testRequestTrustsOnlyTheDomain(string $endpoint, bool $trusted): void
    {
        $container = new Container();
        $container->set('deploymentHostname', fn () => new DeploymentHostname('cloud.example.com', 'appwrite'));
        $request = new Container($container);
        (require __DIR__ . '/../../../../app/init/resources/request.php')($request);

        $this->assertSame($trusted, $request->get('deploymentHostname')->isValid(\parse_url($endpoint, PHP_URL_HOST)));
    }
}
