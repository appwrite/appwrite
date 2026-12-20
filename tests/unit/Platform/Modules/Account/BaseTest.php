<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Account;

use Appwrite\Network\Https;
use Appwrite\Platform\Modules\Account\Base;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Request;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Database\Document;

/**
 * A request that came to a given host and port.
 */
final class FakeRequest extends Request
{
    public function __construct(private readonly string $hostname, private readonly string $port)
    {
    }

    #[\Override]
    public function getHostname(): string
    {
        return $this->hostname;
    }

    #[\Override]
    public function getPort(): string
    {
        return $this->port;
    }
}

/**
 * The stock OAuth2 flow, with what a test reads from it.
 */
class StockFlow extends Base
{
    public function callbackFor(string $provider, Document $project, Request $request): string
    {
        return $this->getOAuth2Callback($provider, $project, $request);
    }

    /**
     * @return array<string, mixed>
     */
    public function providerFor(string $provider): array
    {
        return $this->getOAuth2Provider($provider);
    }
}

/**
 * A flow on a route of its own, with a provider the config does not list.
 */
final class OwnRouteFlow extends StockFlow
{
    #[\Override]
    protected function getOAuth2CallbackPath(string $provider, Document $project): string
    {
        return '/v1/own/callback';
    }

    #[\Override]
    protected function getOAuth2Provider(string $provider): array
    {
        return $provider === 'own' ? ['name' => 'Own', 'class' => 'Acme\\OwnProvider'] : parent::getOAuth2Provider($provider);
    }
}

/**
 * A project that names a callback route of its own.
 */
final class OwnCallbackProject extends Project
{
    #[\Override]
    public function getOAuth2CallbackPath(string $provider): string
    {
        return '/v1/own/' . $provider . '/' . $this->getId();
    }
}

/**
 * The start and the end of an OAuth2 flow read the callback URL and the provider
 * from here, so a flow on a route of its own changes the path and the provider in
 * one place and both ends still agree.
 */
final class BaseTest extends TestCase
{
    private string|false $forceHttps = false;

    /** @var array<string, mixed>|null */
    private ?array $providers = null;

    protected function setUp(): void
    {
        $this->forceHttps = \getenv(Https::VARIABLE_FORCE);
        $this->providers = Config::getParam('oAuthProviders', null);
    }

    protected function tearDown(): void
    {
        \putenv($this->forceHttps === false ? Https::VARIABLE_FORCE : Https::VARIABLE_FORCE . '=' . $this->forceHttps);
        Config::setParam('oAuthProviders', $this->providers);
    }

    /**
     * @return \Iterator<string, array{?string, string, string, string}>
     */
    public static function callbacks(): \Iterator
    {
        yield 'https on its default port' => ['enabled', 'cloud.example.com', '443', 'https://cloud.example.com'];
        yield 'https, the host names no port' => ['enabled', 'cloud.example.com', '', 'https://cloud.example.com'];
        yield 'https on another port' => ['enabled', 'localhost', '8443', 'https://localhost:8443'];
        yield 'http on its default port' => ['disabled', 'localhost', '80', 'http://localhost'];
        yield 'http on another port' => ['disabled', 'localhost', '9501', 'http://localhost:9501'];
        yield 'http when the variable is empty' => ['', 'localhost', '80', 'http://localhost'];
        yield 'http when the variable holds a legacy value' => ['true', 'cloud.example.com', '80', 'http://cloud.example.com'];
        yield 'http when the variable is unset' => [null, 'cloud.example.com', '', 'http://cloud.example.com'];
    }

    #[DataProvider('callbacks')]
    public function testOAuth2CallbackIsOnTheHostTheRequestCameTo(?string $forceHttps, string $hostname, string $port, string $origin): void
    {
        \putenv($forceHttps === null ? Https::VARIABLE_FORCE : Https::VARIABLE_FORCE . '=' . $forceHttps);
        $project = new Document(['$id' => 'shop']);
        $request = new FakeRequest($hostname, $port);

        $this->assertSame($origin . '/v1/account/sessions/oauth2/callback/github/shop', (new StockFlow())->callbackFor('github', $project, $request));
        $this->assertSame($origin . '/v1/own/callback', (new OwnRouteFlow())->callbackFor('own', $project, $request), 'A flow on a route of its own changes the path, not the host.');
    }

    public function testOAuth2CallbackPathIsTheProjects(): void
    {
        \putenv(Https::VARIABLE_FORCE . '=' . Https::ENABLED);
        $request = new FakeRequest('cloud.example.com', '443');

        $this->assertSame('https://cloud.example.com/v1/account/sessions/oauth2/callback/github/shop', (new StockFlow())->callbackFor('github', new Project(['$id' => 'shop']), $request));
        $this->assertSame('https://cloud.example.com/v1/own/github/shop', (new StockFlow())->callbackFor('github', new OwnCallbackProject(['$id' => 'shop']), $request));
    }

    public function testOAuth2ProviderIsWhatTheConfigListsForIt(): void
    {
        $github = ['name' => 'GitHub', 'enabled' => true, 'mock' => false, 'class' => 'Appwrite\\Auth\\OAuth2\\Github'];
        Config::setParam('oAuthProviders', ['github' => $github]);

        $this->assertSame($github, (new StockFlow())->providerFor('github'));
        $this->assertSame([], (new StockFlow())->providerFor('own'), 'The config does not list it.');
    }

    public function testOAuth2ProviderOfAFlowCanBeOneTheConfigDoesNotList(): void
    {
        $github = ['name' => 'GitHub', 'enabled' => true, 'mock' => false, 'class' => 'Appwrite\\Auth\\OAuth2\\Github'];
        Config::setParam('oAuthProviders', ['github' => $github]);

        $this->assertSame(['name' => 'Own', 'class' => 'Acme\\OwnProvider'], (new OwnRouteFlow())->providerFor('own'));
        $this->assertSame($github, (new OwnRouteFlow())->providerFor('github'));
    }
}
