<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use Appwrite\Network\InternalHosts;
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
    private const array PLATFORM_HOSTNAMES = [self::DOMAIN];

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
            $refused = $protection->refuses(self::JOBS_HOST, self::PLATFORM_HOSTNAMES, self::JOBS_HOST, self::DIRECT);

            $this->assertFalse($refused, 'A direct jobs callback must pass router protection (#15047)');
        });
    }

    public function testProxiedJobsHostIsRefused(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertTrue($protection->refuses(self::JOBS_HOST, self::PLATFORM_HOSTNAMES, self::JOBS_HOST, self::PROXIED));
        });
    }

    public function testUnknownHostIsRefused(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertTrue($protection->refuses(self::UNKNOWN, self::PLATFORM_HOSTNAMES, self::UNKNOWN, self::DIRECT));
            $this->assertTrue($protection->refuses(self::UNKNOWN, self::PLATFORM_HOSTNAMES, self::UNKNOWN, self::PROXIED));
        });
    }

    public function testPlatformHostnameIsServed(): void
    {
        $this->withProtection(function (RouterProtection $protection): void {
            $this->assertFalse($protection->refuses(self::DOMAIN, self::PLATFORM_HOSTNAMES, self::DOMAIN, self::DIRECT));
            $this->assertFalse($protection->refuses(self::DOMAIN, self::PLATFORM_HOSTNAMES, self::DOMAIN, Https::SCHEME));
        });
    }

    public function testNothingIsRefusedWhenDisabled(): void
    {
        $this->withEnvironment([
            RouterProtection::VARIABLE => Https::DISABLED,
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
        ], function (): void {
            $protection = RouterProtection::fromEnvironment();

            $this->assertFalse($protection->refuses(self::UNKNOWN, self::PLATFORM_HOSTNAMES, self::UNKNOWN, self::PROXIED));
            $this->assertFalse($protection->refuses(self::JOBS_HOST, self::PLATFORM_HOSTNAMES, self::JOBS_HOST, self::PROXIED));
        });
    }

    public function testProtectionIsDisabledByDefault(): void
    {
        $this->withEnvironment([], function (): void {
            $this->assertFalse(RouterProtection::fromEnvironment()->refuses(self::UNKNOWN, self::PLATFORM_HOSTNAMES, self::UNKNOWN, self::PROXIED));
        });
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
            $test(RouterProtection::fromEnvironment());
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
