<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\InternalHosts;
use Appwrite\Network\PlatformHosts;
use Appwrite\Network\Validator\Origin;
use Appwrite\Network\Validator\Redirect;
use PHPUnit\Framework\TestCase;

final class PlatformHostsTest extends TestCase
{
    use Environment;

    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string DOMAIN = 'appwrite.example.com';
    private const string MIGRATION_HOST = 'appwrite';
    private const string JOBS_ENDPOINT = 'http://appwrite-jobs';
    private const string JOBS_HOST = 'appwrite-jobs';
    private const string PREVIEW = 'custom.example.com';
    private const string CALLBACK_PATH = '/v1/account/sessions/oauth2/callback/mock/console';
    private const string PLATFORM = __DIR__ . '/../../../app/config/platform.php';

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

    public function testInternalHostTheEditionListsIsServedOnlyDirectly(): void
    {
        $this->withPlatform(function (array $platform): void {
            $hosts = PlatformHosts::fromPlatform([
                ...$platform,
                'hostnames' => [...$platform['hostnames'], self::MIGRATION_HOST, self::JOBS_HOST, \strtoupper(self::MIGRATION_HOST)],
            ]);

            $this->assertFalse($hosts->serves(self::MIGRATION_HOST, self::MIGRATION_HOST, self::PROXIED), 'A proxied request to a migration host the edition lists is not a platform request');
            $this->assertFalse($hosts->serves(self::JOBS_HOST, self::JOBS_HOST, self::PROXIED), 'A proxied request to a jobs host the edition lists is not a platform request');
            $this->assertFalse($hosts->serves(\strtoupper(self::MIGRATION_HOST), \strtoupper(self::MIGRATION_HOST), self::PROXIED), 'An internal host is matched whatever its case');
            $this->assertTrue($hosts->serves(self::MIGRATION_HOST, self::MIGRATION_HOST, self::DIRECT), 'A direct request to a migration host the edition lists is served by the platform');
            $this->assertTrue($hosts->serves(self::DOMAIN, self::DOMAIN, self::PROXIED), 'A proxied request to the edition\'s public domain is served by the platform');
        });
    }

    public function testDirectRequestIsServedWhateverHostnameItNames(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $this->assertTrue($hosts->serves(self::PREVIEW, self::MIGRATION_HOST, self::DIRECT), 'A direct request on the Docker network is the platform\'s whatever hostname it previews');
            $this->assertFalse($hosts->serves(self::PREVIEW, self::MIGRATION_HOST, self::PROXIED), 'A proxied request previewing another hostname is not the platform\'s');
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

    public function testInternalHostsAreAllowedOriginsAndRedirects(): void
    {
        $this->withHosts(function (PlatformHosts $hosts): void {
            $origin = new Origin($hosts->reserved(), []);
            $redirect = new Redirect($hosts->reserved(), []);

            $this->assertTrue($redirect->isValid('http://' . self::MIGRATION_HOST . self::CALLBACK_PATH), 'An OAuth2 callback on the migration host is an allowed redirect');
            $this->assertTrue($redirect->isValid('http://' . self::JOBS_HOST . self::CALLBACK_PATH), 'An OAuth2 callback on the jobs host is an allowed redirect');
            $this->assertTrue($origin->isValid('http://' . self::MIGRATION_HOST), 'The migration host is an allowed origin');
            $this->assertTrue($origin->isValid('http://' . self::JOBS_HOST), 'The jobs host is an allowed origin');
            $this->assertTrue($redirect->isValid('https://' . self::DOMAIN . self::CALLBACK_PATH), 'The public domain is an allowed redirect');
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
}
