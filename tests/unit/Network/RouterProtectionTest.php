<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use Appwrite\Network\InternalHosts;
use Appwrite\Network\PlatformHosts;
use Appwrite\Network\RouterProtection;
use PHPUnit\Framework\TestCase;

final class RouterProtectionTest extends TestCase
{
    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string JOBS_ENDPOINT = 'http://appwrite';
    private const string JOBS_HOST = 'appwrite';
    private const string DOMAIN = 'appwrite.example.com';
    private const string UNKNOWN = 'unknown.example.com';
    private const string MIGRATION_HOST = 'appwrite';
    private const array PLATFORM_HOSTNAMES = [self::DOMAIN];
    private const string PLATFORM = __DIR__ . '/../../../app/config/platform.php';

    private const array VARIABLES = [
        RouterProtection::VARIABLE,
        InternalHosts::VARIABLE_JOBS_ENDPOINT,
        InternalHosts::VARIABLE_MIGRATION_HOST,
        InternalHosts::VARIABLE_DOMAIN,
        InternalHosts::VARIABLE_CONSOLE_DOMAIN,
    ];

    public function testDirectJobsCallbackIsServed(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $refused = $protection->refuses(self::JOBS_HOST, self::JOBS_HOST, self::DIRECT);

            $this->assertFalse($refused, 'A direct jobs callback must pass router protection (#15047)');
        });
    }

    public function testProxiedJobsHostIsRefused(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertTrue($protection->refuses(self::JOBS_HOST, self::JOBS_HOST, self::PROXIED), 'A proxied request to the jobs host gets router protection');
        });
    }

    public function testUnknownHostIsRefused(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertTrue($protection->refuses(self::UNKNOWN, self::UNKNOWN, self::DIRECT), 'A direct request to an unknown host is refused');
            $this->assertTrue($protection->refuses(self::UNKNOWN, self::UNKNOWN, self::PROXIED), 'A proxied request to an unknown host is refused');
        });
    }

    public function testPlatformHostnameIsServed(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertFalse($protection->refuses(self::DOMAIN, self::DOMAIN, self::DIRECT), 'A direct request to the platform domain is served');
            $this->assertFalse($protection->refuses(self::DOMAIN, self::DOMAIN, Https::SCHEME), 'A proxied request to the platform domain is served');
        });
    }

    public function testNothingIsRefusedWhenDisabled(): void
    {
        $this->withEnvironment([
            RouterProtection::VARIABLE => Https::DISABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
        ], function (): void {
            $protection = RouterProtection::fromEnvironment(self::hosts());

            $this->assertFalse($protection->refuses(self::UNKNOWN, self::UNKNOWN, self::PROXIED), 'Disabled protection refuses no unknown host');
            $this->assertFalse($protection->refuses(self::JOBS_HOST, self::JOBS_HOST, self::PROXIED), 'Disabled protection refuses no proxied jobs host');
        });
    }

    public function testProtectionIsDisabledByDefault(): void
    {
        $this->withEnvironment([], function (): void {
            $this->assertFalse(RouterProtection::fromEnvironment(self::hosts())->refuses(self::UNKNOWN, self::UNKNOWN, self::PROXIED), 'Protection is disabled unless enabled');
        });
    }

    public function testProxiedMigrationHostIsRefused(): void
    {
        $this->withEnvironment([
            RouterProtection::VARIABLE => Https::ENABLED,
            InternalHosts::VARIABLE_MIGRATION_HOST => self::MIGRATION_HOST,
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
            InternalHosts::VARIABLE_CONSOLE_DOMAIN => self::DOMAIN,
        ], function (): void {
            $platform = include self::PLATFORM;

            $this->assertIsArray($platform, 'The platform config is an array');

            $protection = RouterProtection::fromEnvironment(PlatformHosts::fromPlatform($platform));

            $this->assertTrue($protection->refuses(self::MIGRATION_HOST, self::MIGRATION_HOST, self::PROXIED), 'A proxied request to the migration host gets router protection');
            $this->assertFalse($protection->refuses(self::MIGRATION_HOST, self::MIGRATION_HOST, self::DIRECT), 'A direct request to the migration host passes router protection');
        });
    }

    private static function hosts(): PlatformHosts
    {
        return new PlatformHosts(self::PLATFORM_HOSTNAMES, InternalHosts::fromEnvironment());
    }

    /**
     * @param \Closure(RouterProtection): void $test
     */
    private function withProtection(\Closure $test): void
    {
        $this->withEnvironment([
            RouterProtection::VARIABLE => Https::ENABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            InternalHosts::VARIABLE_MIGRATION_HOST => '',
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
        ], function () use ($test): void {
            $test(RouterProtection::fromEnvironment(self::hosts()));
        });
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
