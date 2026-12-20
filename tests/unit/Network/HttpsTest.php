<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use Appwrite\Network\InternalHosts;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class HttpsTest extends TestCase
{
    private const string PORT = '80';
    private const string PROTOCOL = 'http';
    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string JOBS_ENDPOINT = 'http://appwrite';
    private const string DOMAIN = 'appwrite.example.com';

    private const array VARIABLES = [
        Https::VARIABLE_FORCE,
        InternalHosts::VARIABLE_JOBS_ENDPOINT,
        InternalHosts::VARIABLE_MIGRATION_HOST,
        InternalHosts::VARIABLE_DOMAIN,
        InternalHosts::VARIABLE_CONSOLE_DOMAIN,
    ];

    public function testDirectJobsCallbackIsServedWithoutMigrationHost(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            InternalHosts::VARIABLE_MIGRATION_HOST => '',
        ], function (): void {
            $refused = Https::fromEnvironment(self::PORT)->refuses(self::PROTOCOL, 'appwrite', self::DIRECT);

            $this->assertFalse($refused, 'A direct jobs callback must pass forced HTTPS (#15047)');
        });
    }

    #[DataProvider('jobsHostCases')]
    public function testJobsHostIsServedOnlyWhenDirect(string $host, string $forwardedProtocol, bool $expected): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            InternalHosts::VARIABLE_MIGRATION_HOST => '',
        ], function () use ($host, $forwardedProtocol, $expected): void {
            $refused = Https::fromEnvironment(self::PORT)->refuses(self::PROTOCOL, $host, $forwardedProtocol);

            $this->assertSame($expected, $refused);
        });
    }

    /**
     * @return \Iterator<string, array{0: string, 1: string, 2: bool}>
     */
    public static function jobsHostCases(): \Iterator
    {
        yield 'host with port' => ['appwrite:80', self::DIRECT, false];
        yield 'upper case host' => ['APPWRITE', self::DIRECT, false];
        yield 'spoofed through the proxy' => ['appwrite', self::PROXIED, true];
        yield 'spoofed through the proxy with port' => ['appwrite:80', self::PROXIED, true];
        yield 'not a bare authority' => ['appwrite@evil', self::DIRECT, true];
    }

    public function testUnconfiguredInternalHostsAreRefused(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
        ], function (): void {
            $https = Https::fromEnvironment(self::PORT);

            $this->assertTrue($https->refuses(self::PROTOCOL, self::DOMAIN, self::DIRECT));
            $this->assertTrue($https->refuses(self::PROTOCOL, 'appwrite', self::DIRECT));
        });
    }

    public function testMigrationHostIsServedOnlyWhenDirect(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
            InternalHosts::VARIABLE_MIGRATION_HOST => 'appwrite-internal',
        ], function (): void {
            $https = Https::fromEnvironment(self::PORT);

            $this->assertFalse($https->refuses(self::PROTOCOL, 'appwrite-internal', self::DIRECT));
            $this->assertFalse($https->refuses(self::PROTOCOL, 'appwrite-internal:' . self::PORT, self::DIRECT));
            $this->assertTrue($https->refuses(self::PROTOCOL, 'appwrite-internal', self::PROXIED));
        });
    }

    public function testLocalhostIsServedEvenWhenProxied(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
        ], function (): void {
            $https = Https::fromEnvironment(self::PORT);

            $this->assertFalse($https->refuses(self::PROTOCOL, 'localhost', self::PROXIED));
            $this->assertFalse($https->refuses(self::PROTOCOL, 'localhost:' . self::PORT, self::PROXIED));
            $this->assertTrue($https->refuses(self::PROTOCOL, 'localhost:8080', self::PROXIED));
        });
    }

    public function testHttpsIsNeverRefused(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
        ], function (): void {
            $https = Https::fromEnvironment(self::PORT);

            $this->assertFalse($https->refuses(Https::SCHEME, self::DOMAIN, Https::SCHEME));
            $this->assertFalse($https->refuses(Https::SCHEME, 'appwrite', self::PROXIED));
        });
    }

    public function testNothingIsRefusedWhenNotEnforced(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::DISABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
        ], function (): void {
            $https = Https::fromEnvironment(self::PORT);

            $this->assertFalse($https->refuses(self::PROTOCOL, self::DOMAIN, self::PROXIED));
            $this->assertFalse($https->refuses(self::PROTOCOL, 'appwrite', self::PROXIED));
        });
    }

    #[DataProvider('forceCases')]
    public function testOnlyEnabledForcesHttps(?string $force, bool $enabled, string $scheme): void
    {
        $variables = $force === null ? [] : [Https::VARIABLE_FORCE => $force];

        $this->withEnvironment($variables, function () use ($enabled, $scheme): void {
            $this->assertSame($enabled, Https::enabled());
            $this->assertSame($scheme, Https::scheme());
        });
    }

    /**
     * @return \Iterator<string, array{0: ?string, 1: bool, 2: string}>
     */
    public static function forceCases(): \Iterator
    {
        yield 'unset' => [null, false, 'http'];
        yield 'empty' => ['', false, 'http'];
        yield 'disabled' => [Https::DISABLED, false, 'http'];
        yield 'legacy true' => ['true', false, 'http'];
        yield 'upper case enabled' => ['ENABLED', false, 'http'];
        yield 'enabled' => [Https::ENABLED, true, 'https'];
    }

    /**
     * @param array<string, string> $variables the variables of VARIABLES left out are unset
     * @param \Closure(): void $test
     */
    private function withEnvironment(array $variables, \Closure $test): void
    {
        $previous = [];
        foreach (self::VARIABLES as $name) {
            $previous[$name] = \getenv($name);
        }

        try {
            foreach (self::VARIABLES as $name) {
                \putenv(\array_key_exists($name, $variables) ? $name . '=' . $variables[$name] : $name);
            }

            $test();
        } finally {
            foreach ($previous as $name => $value) {
                \putenv($value === false ? $name : $name . '=' . $value);
            }
        }
    }
}
