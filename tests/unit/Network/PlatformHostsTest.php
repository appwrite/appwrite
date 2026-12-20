<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\InternalHosts;
use Appwrite\Network\PlatformHosts;
use PHPUnit\Framework\TestCase;

final class PlatformHostsTest extends TestCase
{
    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string DOMAIN = 'appwrite.example.com';
    private const string MIGRATION_HOST = 'appwrite';
    private const string JOBS_ENDPOINT = 'http://appwrite-jobs';
    private const string JOBS_HOST = 'appwrite-jobs';
    private const string PLATFORM = __DIR__ . '/../../../app/config/platform.php';

    private const array VARIABLES = [
        InternalHosts::VARIABLE_JOBS_ENDPOINT,
        InternalHosts::VARIABLE_MIGRATION_HOST,
        InternalHosts::VARIABLE_DOMAIN,
        InternalHosts::VARIABLE_CONSOLE_DOMAIN,
    ];

    public function testMigrationHostIsNotAPlatformHostname(): void
    {
        $this->withPlatform(function (array $platform): void {
            $this->assertNotContains(self::MIGRATION_HOST, $platform['hostnames'], 'A proxied request to the migration host must not pass as a platform host');
        });
    }

    public function testDirectMigrationHostIsServed(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $this->assertTrue($hosts->serves(self::MIGRATION_HOST, self::MIGRATION_HOST, self::DIRECT), 'A direct request to the migration host is served by the platform');
            $this->assertTrue($hosts->serves(self::MIGRATION_HOST, self::MIGRATION_HOST . ':80', self::DIRECT), 'A direct request to the migration host with a port is served by the platform');
        });
    }

    public function testProxiedMigrationHostIsNotServed(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $this->assertFalse($hosts->serves(self::MIGRATION_HOST, self::MIGRATION_HOST, self::PROXIED), 'A proxied request to the migration host is not a platform request');
            $this->assertFalse($hosts->serves(self::MIGRATION_HOST, self::MIGRATION_HOST . ':80', self::PROXIED), 'A proxied request to the migration host with a port is not a platform request');
        });
    }

    public function testDirectJobsHostIsServed(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $this->assertTrue($hosts->serves(self::JOBS_HOST, self::JOBS_HOST, self::DIRECT), 'A direct jobs callback is served by the platform');
            $this->assertTrue($hosts->serves(self::JOBS_HOST, self::JOBS_HOST . ':80', self::DIRECT), 'A direct jobs callback with a port is served by the platform');
        });
    }

    public function testProxiedJobsHostIsNotServed(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $this->assertFalse($hosts->serves(self::JOBS_HOST, self::JOBS_HOST, self::PROXIED), 'A proxied request to the jobs host is not a platform request');
            $this->assertFalse($hosts->serves(self::JOBS_HOST, self::JOBS_HOST . ':80', self::PROXIED), 'A proxied request to the jobs host with a port is not a platform request');
        });
    }

    public function testPublicDomainIsServed(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $this->assertTrue($hosts->serves(self::DOMAIN, self::DOMAIN, self::DIRECT), 'A direct request to the public domain is served by the platform');
            $this->assertTrue($hosts->serves(self::DOMAIN, self::DOMAIN, self::PROXIED), 'A proxied request to the public domain is served by the platform');
        });
    }

    public function testReservedHoldsPlatformAndInternalHosts(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $reserved = $hosts->reserved();

            $this->assertContains(self::DOMAIN, $reserved, 'The public domain is reserved');
            $this->assertContains(self::MIGRATION_HOST, $reserved, 'The migration host stays reserved as a rule domain');
            $this->assertContains(self::JOBS_HOST, $reserved, 'The jobs endpoint host is reserved as a rule domain');
            $this->assertSame(\array_values(\array_unique($reserved)), $reserved, 'Reserved hosts are a unique list');
        });
    }

    /**
     * @param \Closure(PlatformHosts): void $test
     */
    private function withHosts(\Closure $test): void
    {
        $this->withPlatform(function (array $platform) use ($test): void {
            $test(PlatformHosts::fromPlatform($platform));
        });
    }

    /**
     * @param \Closure(array<string, mixed>): void $test
     */
    private function withPlatform(\Closure $test): void
    {
        $this->withEnvironment([
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
            InternalHosts::VARIABLE_CONSOLE_DOMAIN => self::DOMAIN,
            InternalHosts::VARIABLE_MIGRATION_HOST => self::MIGRATION_HOST,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
        ], function () use ($test): void {
            $platform = include self::PLATFORM;

            $this->assertIsArray($platform, 'The platform config is an array');

            $test($platform);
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
