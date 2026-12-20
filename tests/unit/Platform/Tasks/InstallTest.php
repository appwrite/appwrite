<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Docker\Compose\Generator;
use Appwrite\Installer\Scheme;
use Appwrite\Network\Https;
use Appwrite\Platform\Tasks\Install;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Psr7\Header;

final class InstallTest extends TestCase
{
    private const string COMPOSE_FILE = 'docker-compose.yml';
    private const string ENV_FILE = '.env';
    private const string PUBLIC_DOMAIN = 'appwrite.example.com';
    private const string LEGACY_TRUE = 'true';

    private string $directory = '';

    protected function tearDown(): void
    {
        if ($this->directory === '') {
            return;
        }

        foreach ([self::COMPOSE_FILE, self::ENV_FILE] as $file) {
            @\unlink($this->directory . '/' . $file);
        }

        @\rmdir($this->directory);
        $this->directory = '';
    }

    /**
     * @return array<string, array<string, mixed>>
     */
    private static function variables(string $signingKey): array
    {
        return [
            '_APP_SIGNING_KEY_V1' => ['name' => '_APP_SIGNING_KEY_V1', 'default' => $signingKey, 'filter' => 'token'],
        ];
    }

    /**
     * @return array<string, array<string, mixed>>
     */
    private static function httpsVariables(string $domain, string $default): array
    {
        return [
            '_APP_DOMAIN' => ['name' => '_APP_DOMAIN', 'default' => $domain, 'filter' => ''],
            Scheme::VARIABLE => ['name' => Scheme::VARIABLE, 'default' => $default, 'filter' => ''],
        ];
    }

    private static function env(?string $value): string
    {
        $env = '_APP_DOMAIN=' . self::PUBLIC_DOMAIN . "\n";

        return $value === null ? $env : $env . Scheme::VARIABLE . '=' . $value . "\n";
    }

    private static function compose(bool $redirect, ?string $inline = null, bool $commented = false): string
    {
        $router = 'traefik.http.routers.' . Generator::ROUTER_HTTPS_REDIRECT;
        $middleware = 'traefik.http.middlewares.' . Generator::ROUTER_HTTPS_REDIRECT . '.redirectscheme';
        $labels = [
            'traefik.enable=true',
            'traefik.constraint-label-stack=appwrite',
            'traefik.http.routers.appwrite_api_http.entrypoints=appwrite_web',
            'traefik.http.routers.appwrite_api_http.rule=PathPrefix(`/`)',
            'traefik.http.routers.appwrite_api_http.service=appwrite_api',
        ];
        $redirects = [
            $router . '.entrypoints=appwrite_web',
            $router . '.rule=(Host(`${_APP_DOMAIN}`) || Host(`${_APP_CONSOLE_DOMAIN:-${_APP_DOMAIN}}`)) && !PathPrefix(`/.well-known/acme-challenge`)',
            $router . '.priority=2000',
            $router . '.middlewares=' . Generator::ROUTER_HTTPS_REDIRECT,
            $router . '.service=noop@internal',
            $middleware . '.scheme=https',
            $middleware . '.permanent=true',
        ];
        $item = static fn (string $label): string => '      - ' . $label;
        $comment = static fn (string $label): string => '      # - ' . $label;

        $environment = [
            '_APP_ENV',
            '_APP_OPTIONS_ROUTER_PROTECTION',
            $inline === null ? Scheme::VARIABLE : Scheme::VARIABLE . '=' . $inline,
            '_APP_OPTIONS_ROUTER_FORCE_HTTPS',
            '_APP_DOMAIN',
        ];

        $lines = [
            'services:',
            '  traefik:',
            '    image: traefik:3.8',
            '    container_name: appwrite-traefik',
            '    ports:',
            '      - ${_APP_HTTP_PORT:-80}:80',
            '      - ${_APP_HTTPS_PORT:-443}:443',
            '  appwrite:',
            '    container_name: appwrite',
            '    image: appwrite/appwrite:1.9.0',
            '    labels:',
            ...\array_map($item, $labels),
            ...\array_map($commented ? $comment : $item, $redirect || $commented ? $redirects : []),
            '    environment:',
            ...\array_map(static fn (string $variable): string => '      - ' . $variable, $environment),
        ];

        return \implode("\n", $lines) . "\n";
    }

    private function installer(): Install
    {
        $this->directory = \sys_get_temp_dir() . '/appwrite-install-test-' . \bin2hex(\random_bytes(8));
        $this->assertTrue(\mkdir($this->directory, 0755, true));

        return new class ($this->directory) extends Install {
            public function __construct(string $path)
            {
                parent::__construct();
                $this->path = $path;
                $this->isLocalInstall = false;
            }
        };
    }

    /**
     * @param array<string, array<string, mixed>> $vars
     * @return array<string, array<string, mixed>>
     */
    private function existingVariables(Install $installer, array $vars, string $compose, string $env): array
    {
        $call = \Closure::bind(static fn (Install $installer): array => $installer->existingVariables($vars, $compose, $env), null, Install::class);

        return $call($installer);
    }

    /**
     * @param array<string, mixed> $input
     */
    private function httpsRedirect(Install $installer, array $input, bool $explicit): bool
    {
        $call = \Closure::bind(static fn (Install $installer): bool => $installer->httpsRedirect($input, $explicit), null, Install::class);

        return $call($installer);
    }

    /**
     * @param array<string, mixed> $input
     * @return array{httpsRedirect: bool, httpsPort: string}
     */
    private function httpsParameters(Install $installer, array $input, string $httpsPort, bool $explicit): array
    {
        $call = \Closure::bind(static fn (Install $installer): array => $installer->httpsParameters($input, $httpsPort, $explicit), null, Install::class);

        return $call($installer);
    }

    private function reusesExistingConfig(Install $installer, bool $isUpgrade): bool
    {
        $call = \Closure::bind(static fn (Install $installer): bool => $installer->reusesExistingConfig($isUpgrade), null, Install::class);

        return $call($installer);
    }

    private static function requestedHttps(?string $value): ?string
    {
        $call = \Closure::bind(static fn (Install $installer): ?string => $installer->requestedHttps($value), null, Install::class);

        return $call(new Install());
    }

    private function reusedHttps(Install $installer, string $requested, bool $explicit): string
    {
        $call = \Closure::bind(static fn (Install $installer): string => $installer->reusedHttps($requested, $explicit), null, Install::class);

        return $call($installer);
    }

    private static function nonstandardHttpsWarning(string $value): ?string
    {
        $call = \Closure::bind(static fn (Install $installer): ?string => $installer->nonstandardHttpsWarning($value), null, Install::class);

        return $call(new Install());
    }

    /**
     * @param array<string, mixed> $input
     * @return array<string, string>
     */
    private static function apiHeaders(array $input): array
    {
        $call = \Closure::bind(static fn (Install $installer): array => $installer->apiHeaders($input), null, Install::class);

        return $call(new Install());
    }

    private function write(string $file, string $content): void
    {
        $this->assertNotFalse(\file_put_contents($this->directory . '/' . $file, $content));
    }

    public function testFreshInstallGeneratesSigningKey(): void
    {
        $input = (new Install())->prepareEnvironmentVariables([], self::variables(''), shouldGenerateSecrets: true);

        $this->assertFalse(EncryptionKey::isInsecure($input['_APP_SIGNING_KEY_V1']));
    }

    public function testUpgradeGeneratesMissingSigningKey(): void
    {
        $input = (new Install())->prepareEnvironmentVariables([], self::variables(''), shouldGenerateSecrets: false);

        $this->assertFalse(EncryptionKey::isInsecure($input['_APP_SIGNING_KEY_V1']));
    }

    public function testUpgradeKeepsExistingSigningKey(): void
    {
        $input = (new Install())->prepareEnvironmentVariables([], self::variables('installed-signing-key'), shouldGenerateSecrets: false);

        $this->assertSame('installed-signing-key', $input['_APP_SIGNING_KEY_V1']);
    }

    /**
     * @return iterable<string, array{string, string, string}>
     */
    public static function existingVariablesProvider(): iterable
    {
        yield 'key missing from both sources' => ['', self::env(null), Scheme::DISABLED];
        yield '.env enabled' => ['', self::env(Scheme::ENABLED), Scheme::ENABLED];
        yield '.env disabled' => ['', self::env(Scheme::DISABLED), Scheme::DISABLED];
        yield '.env empty value' => ['', self::env(''), Scheme::DISABLED];
        yield '.env legacy true is kept' => ['', self::env(self::LEGACY_TRUE), self::LEGACY_TRUE];
        yield 'compose inline enabled' => [self::compose(false, Scheme::ENABLED), '', Scheme::ENABLED];
        yield 'compose inline legacy true is kept' => [self::compose(false, self::LEGACY_TRUE), '', self::LEGACY_TRUE];
        yield 'both sources empty' => ['', '', Scheme::DISABLED];
    }

    #[DataProvider('existingVariablesProvider')]
    public function testExistingVariablesCarriesHttpsOver(string $compose, string $env, string $expected): void
    {
        $vars = $this->existingVariables($this->installer(), self::httpsVariables(self::PUBLIC_DOMAIN, Scheme::ENABLED), $compose, $env);

        $this->assertSame($expected, $vars[Scheme::VARIABLE]['default']);
    }

    public function testExistingVariablesOnlyMergesKnownVariables(): void
    {
        $vars = $this->existingVariables($this->installer(), self::httpsVariables('localhost', Scheme::ENABLED), self::compose(false), self::env(Scheme::ENABLED) . "_APP_UNKNOWN=value\n");

        $this->assertSame(self::PUBLIC_DOMAIN, $vars['_APP_DOMAIN']['default']);
        $this->assertSame(['_APP_DOMAIN', Scheme::VARIABLE], \array_keys($vars));
    }

    /**
     * @return iterable<string, array{array<string, string>, string, string, bool, string}>
     */
    public static function prepareEnvironmentVariablesProvider(): iterable
    {
        yield 'fresh public domain' => [[], self::PUBLIC_DOMAIN, Scheme::ENABLED, true, Scheme::ENABLED];
        yield 'fresh localhost' => [[], 'localhost', Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'fresh lan domain' => [[], 'nas.lan', Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'fresh single label' => [[], 'appwrite', Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'fresh explicit disabled' => [[Scheme::VARIABLE => Scheme::DISABLED], self::PUBLIC_DOMAIN, Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'fresh explicit empty on a public domain' => [[Scheme::VARIABLE => ''], self::PUBLIC_DOMAIN, Scheme::ENABLED, true, Scheme::ENABLED];
        yield 'fresh explicit empty on localhost' => [[Scheme::VARIABLE => ''], 'localhost', Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'fresh domain from user input' => [['_APP_DOMAIN' => self::PUBLIC_DOMAIN], 'localhost', Scheme::ENABLED, true, Scheme::ENABLED];
        yield 'existing keeps enabled' => [[], 'localhost', Scheme::ENABLED, false, Scheme::ENABLED];
        yield 'existing keeps disabled' => [[], self::PUBLIC_DOMAIN, Scheme::DISABLED, false, Scheme::DISABLED];
        yield 'existing explicit enabled' => [[Scheme::VARIABLE => Scheme::ENABLED], self::PUBLIC_DOMAIN, Scheme::DISABLED, false, Scheme::ENABLED];
    }

    /**
     * @param array<string, string> $userInput
     */
    #[DataProvider('prepareEnvironmentVariablesProvider')]
    public function testPrepareEnvironmentVariablesResolvesHttps(array $userInput, string $domain, string $default, bool $fresh, string $expected): void
    {
        $input = (new Install())->prepareEnvironmentVariables($userInput, self::httpsVariables($domain, $default), $fresh);

        $this->assertSame($expected, $input[Scheme::VARIABLE]);
    }

    public function testPrepareEnvironmentVariablesResolvesHttpsWithExternalDatabase(): void
    {
        $vars = self::httpsVariables('localhost', Scheme::ENABLED);
        $vars['_APP_DB_HOST'] = ['name' => '_APP_DB_HOST', 'default' => 'db.example.com', 'filter' => ''];

        $input = (new Install())->prepareEnvironmentVariables([], $vars, shouldGenerateSecrets: true);

        $this->assertSame('db.example.com', $input['_APP_DB_HOST']);
        $this->assertSame(Scheme::DISABLED, $input[Scheme::VARIABLE]);
    }

    /**
     * @return iterable<string, array{?string, ?string, string, bool, bool}>
     */
    public static function httpsRedirectProvider(): iterable
    {
        yield 'nothing on disk' => [null, null, Scheme::ENABLED, false, true];
        yield '.env enabled without the router' => [self::compose(false), self::env(Scheme::ENABLED), Scheme::ENABLED, false, false];
        yield '.env enabled with the router' => [self::compose(true), self::env(Scheme::ENABLED), Scheme::ENABLED, false, true];
        yield '.env enabled with a commented-out router' => [self::compose(false, commented: true), self::env(Scheme::ENABLED), Scheme::ENABLED, false, false];
        yield '.env without the key' => [self::compose(false), self::env(null), Scheme::ENABLED, false, true];
        yield '.env legacy true turned on' => [self::compose(false), self::env(self::LEGACY_TRUE), Scheme::ENABLED, false, true];
        yield '.env legacy true kept' => [self::compose(false), self::env(self::LEGACY_TRUE), self::LEGACY_TRUE, false, false];
        yield 'compose without .env' => [self::compose(false), null, Scheme::ENABLED, false, true];
        yield 'compose with the router without .env' => [self::compose(true), null, Scheme::ENABLED, false, true];
        yield '.env enabled with an explicit option' => [self::compose(false), self::env(Scheme::ENABLED), Scheme::ENABLED, true, true];
        yield 'disabled with the router' => [self::compose(true), self::env(Scheme::ENABLED), Scheme::DISABLED, false, false];
        yield 'compose inline enabled' => [self::compose(false, Scheme::ENABLED), null, Scheme::ENABLED, false, false];
        yield 'compose inline enabled with an explicit option' => [self::compose(false, Scheme::ENABLED), null, Scheme::ENABLED, true, true];
    }

    #[DataProvider('httpsRedirectProvider')]
    public function testHttpsRedirect(?string $compose, ?string $env, string $value, bool $explicit, bool $expected): void
    {
        $installer = $this->installer();

        if ($compose !== null) {
            $this->write(self::COMPOSE_FILE, $compose);
        }

        if ($env !== null) {
            $this->write(self::ENV_FILE, $env);
        }

        $this->assertSame($expected, $this->httpsRedirect($installer, [Scheme::VARIABLE => $value], $explicit));
    }

    /**
     * @return iterable<string, array{string, string, bool, string}>
     */
    public static function httpsParametersProvider(): iterable
    {
        yield 'enabled on the default port' => [Scheme::ENABLED, '443', true, ''];
        yield 'enabled on a custom port' => [Scheme::ENABLED, '8443', true, '8443'];
        yield 'enabled on a custom port bound to an interface' => [Scheme::ENABLED, '127.0.0.1:8443', true, '8443'];
        yield 'disabled on a custom port' => [Scheme::DISABLED, '8443', false, '8443'];
    }

    #[DataProvider('httpsParametersProvider')]
    public function testHttpsParametersOnAFreshInstall(string $value, string $httpsPort, bool $redirect, string $port): void
    {
        $this->assertSame(
            ['httpsRedirect' => $redirect, 'httpsPort' => $port],
            $this->httpsParameters($this->installer(), [Scheme::VARIABLE => $value], $httpsPort, false),
        );
    }

    public function testHttpsParametersKeepAnUpgradeWithoutTheRouterOnItsPort(): void
    {
        $installer = $this->installer();
        $this->write(self::COMPOSE_FILE, self::compose(false));
        $this->write(self::ENV_FILE, self::env(Scheme::ENABLED));

        $this->assertSame(
            ['httpsRedirect' => false, 'httpsPort' => '8443'],
            $this->httpsParameters($installer, [Scheme::VARIABLE => Scheme::ENABLED], '8443', false),
        );
    }

    /**
     * @return iterable<string, array{bool, bool, bool, bool}>
     */
    public static function reusesExistingConfigProvider(): iterable
    {
        yield 'fresh install over both files' => [true, true, false, true];
        yield 'upgrade over both files' => [true, true, true, false];
        yield 'fresh install over compose only' => [true, false, false, false];
        yield 'fresh install over .env only' => [false, true, false, false];
        yield 'fresh install over nothing' => [false, false, false, false];
    }

    #[DataProvider('reusesExistingConfigProvider')]
    public function testReusesExistingConfig(bool $compose, bool $env, bool $isUpgrade, bool $expected): void
    {
        $installer = $this->installer();

        if ($compose) {
            $this->write(self::COMPOSE_FILE, self::compose(false));
        }

        if ($env) {
            $this->write(self::ENV_FILE, self::env(Scheme::ENABLED));
        }

        $this->assertSame($expected, $this->reusesExistingConfig($installer, $isUpgrade));
    }

    /**
     * @return iterable<string, array{?string, string, bool, string}>
     */
    public static function reusedHttpsProvider(): iterable
    {
        yield 'option enabled over disabled' => [Scheme::DISABLED, Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'option disabled over enabled' => [Scheme::ENABLED, Scheme::DISABLED, true, Scheme::ENABLED];
        yield 'option enabled over a missing value' => [null, Scheme::ENABLED, true, Scheme::DISABLED];
        yield 'toggle enabled over disabled' => [Scheme::DISABLED, Scheme::ENABLED, false, Scheme::DISABLED];
        yield 'toggle disabled over enabled' => [Scheme::ENABLED, Scheme::DISABLED, false, Scheme::ENABLED];
        yield 'toggle enabled over legacy true' => [self::LEGACY_TRUE, Scheme::ENABLED, false, self::LEGACY_TRUE];
    }

    #[DataProvider('reusedHttpsProvider')]
    public function testReusedHttpsKeepsTheExistingValue(?string $existing, string $requested, bool $explicit, string $expected): void
    {
        $installer = $this->installer();
        $this->write(self::COMPOSE_FILE, self::compose(false));
        $this->write(self::ENV_FILE, self::env($existing));

        $this->assertSame($expected, $this->reusedHttps($installer, $requested, $explicit));
    }

    public function testReusedHttpsForwardsTheExistingSchemeToTheApi(): void
    {
        $installer = $this->installer();
        $this->write(self::COMPOSE_FILE, self::compose(true));
        $this->write(self::ENV_FILE, self::env(Scheme::ENABLED));

        $this->assertTrue($this->reusesExistingConfig($installer, false));
        $this->assertSame(
            [Header::HOST => self::PUBLIC_DOMAIN, Https::HEADER_FORWARDED_PROTOCOL => Https::SCHEME],
            self::apiHeaders([
                '_APP_DOMAIN' => self::PUBLIC_DOMAIN,
                Scheme::VARIABLE => $this->reusedHttps($installer, Scheme::DISABLED, false),
            ]),
        );
    }

    /**
     * @return iterable<string, array{?string, ?string}>
     */
    public static function requestedHttpsProvider(): iterable
    {
        yield 'absent' => [null, null];
        yield 'empty' => ['', null];
        yield 'enabled' => [Scheme::ENABLED, Scheme::ENABLED];
        yield 'disabled' => [Scheme::DISABLED, Scheme::DISABLED];
    }

    #[DataProvider('requestedHttpsProvider')]
    public function testRequestedHttpsTreatsAnEmptyOptionAsAbsent(?string $value, ?string $expected): void
    {
        $this->assertSame($expected, self::requestedHttps($value));
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function standardHttpsProvider(): iterable
    {
        yield 'missing' => [''];
        yield 'enabled' => [Scheme::ENABLED];
        yield 'disabled' => [Scheme::DISABLED];
    }

    #[DataProvider('standardHttpsProvider')]
    public function testNoHttpsWarningForAStandardValue(string $value): void
    {
        $this->assertNull(self::nonstandardHttpsWarning($value));
    }

    public function testHttpsWarningNamesTheKeptValueAndTheWayToSwitchHttpsOn(): void
    {
        $warning = self::nonstandardHttpsWarning(self::LEGACY_TRUE);

        $this->assertNotNull($warning, 'A legacy value must warn');
        $this->assertStringContainsString(Scheme::VARIABLE . '=' . self::LEGACY_TRUE, $warning);
        $this->assertStringContainsString("only 'enabled' turns HTTPS on", $warning);
        $this->assertStringContainsString('serves plain HTTP links', $warning);
        $this->assertStringContainsString('--force-https=' . Scheme::ENABLED, $warning);
    }

    public function testApiHeadersForwardHttpsWhenForced(): void
    {
        $this->assertSame(
            [Header::HOST => 'appwrite.example.com', Https::HEADER_FORWARDED_PROTOCOL => Https::SCHEME],
            self::apiHeaders(['_APP_DOMAIN' => 'appwrite.example.com', Scheme::VARIABLE => Scheme::ENABLED]),
        );
    }

    public function testApiHeadersOmitForwardedProtocolWhenNotForced(): void
    {
        $this->assertSame(
            [Header::HOST => 'appwrite.example.com'],
            self::apiHeaders(['_APP_DOMAIN' => 'appwrite.example.com', Scheme::VARIABLE => Scheme::DISABLED]),
        );
    }

    public function testApiHeadersOmitForwardedProtocolWhenUnset(): void
    {
        $this->assertSame(
            [Header::HOST => 'appwrite.example.com'],
            self::apiHeaders(['_APP_DOMAIN' => 'appwrite.example.com']),
        );
    }

    public function testApiHeadersDefaultHostToLocalhost(): void
    {
        $this->assertSame([Header::HOST => 'localhost'], self::apiHeaders([]));
    }
}
