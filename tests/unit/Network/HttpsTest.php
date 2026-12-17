<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use PHPUnit\Framework\TestCase;

final class HttpsTest extends TestCase
{
    private const string PORT = '80';
    private const string PROTOCOL = 'http';
    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string JOBS_ENDPOINT = 'http://appwrite';
    private const string DOMAIN = 'appwrite.example.com';
    private const string VARIABLE_JOBS_ENDPOINT = '_APP_JOBS_ENDPOINT';

    private const array VARIABLES = [
        Https::VARIABLE_FORCE,
        self::VARIABLE_JOBS_ENDPOINT,
        Https::VARIABLE_MIGRATION_HOST,
    ];

    public function testDirectJobsCallbackIsServedWithoutMigrationHost(): void
    {
        $this->withEnvironment([
            Https::VARIABLE_FORCE => Https::ENABLED,
            self::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            Https::VARIABLE_MIGRATION_HOST => '',
        ], function (): void {
            $refused = Https::fromEnvironment(self::PORT)->refuses(self::PROTOCOL, 'appwrite', self::DIRECT);

            $this->assertFalse($refused, 'A direct jobs callback must pass forced HTTPS (#15047)');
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
            self::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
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
            self::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
        ], function (): void {
            $https = Https::fromEnvironment(self::PORT);

            $this->assertFalse($https->refuses(self::PROTOCOL, self::DOMAIN, self::PROXIED));
            $this->assertFalse($https->refuses(self::PROTOCOL, 'appwrite', self::PROXIED));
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
