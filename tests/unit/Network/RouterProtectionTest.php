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
    use Environment;

    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string JOBS_ENDPOINT = 'http://appwrite-jobs';
    private const string JOBS_HOST = 'appwrite-jobs';
    private const string DOMAIN = 'appwrite.example.com';
    private const string UNKNOWN = 'unknown.example.com';
    private const string MIGRATION_HOST = 'appwrite';
    private const array PLATFORM_HOSTNAMES = [self::DOMAIN];
    private const array EDITION_HOSTNAMES = [self::DOMAIN, self::MIGRATION_HOST];
    private const string PLATFORM = __DIR__ . '/../../../app/config/platform.php';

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

    public function testProxiedMigrationHostListedByTheEditionIsRefused(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertTrue($protection->refuses(self::MIGRATION_HOST, self::MIGRATION_HOST, self::PROXIED), 'A proxied request to a migration host the edition lists gets router protection');
            $this->assertFalse($protection->refuses(self::MIGRATION_HOST, self::MIGRATION_HOST, self::DIRECT), 'A direct request to a migration host the edition lists passes router protection');
            $this->assertFalse($protection->refuses(self::DOMAIN, self::DOMAIN, self::PROXIED), 'A proxied request to the edition\'s public domain is served');
        }, self::EDITION_HOSTNAMES);
    }

    /**
     * @param list<string> $hostnames
     */
    private static function hosts(array $hostnames = self::PLATFORM_HOSTNAMES): PlatformHosts
    {
        return new PlatformHosts($hostnames, InternalHosts::fromEnvironment());
    }

    /**
     * @param \Closure(RouterProtection): void $test
     * @param list<string> $hostnames
     */
    private function withProtection(\Closure $test, array $hostnames = self::PLATFORM_HOSTNAMES): void
    {
        $this->withEnvironment([
            RouterProtection::VARIABLE => Https::ENABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            InternalHosts::VARIABLE_MIGRATION_HOST => self::MIGRATION_HOST,
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
        ], function () use ($test, $hostnames): void {
            $test(RouterProtection::fromEnvironment(self::hosts($hostnames)));
        });
    }
}
