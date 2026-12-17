<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\InternalHosts;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class InternalHostsTest extends TestCase
{
    private const string DIRECT = '';
    private const string PROXIED = 'http';
    private const string JOBS_ENDPOINT = 'http://appwrite';
    private const string ADDRESS_ENDPOINT = 'http://[fd00::1]';
    private const string DOMAIN = 'appwrite.example.com';
    private const string CONSOLE_DOMAIN = 'console.example.com';

    private const array VARIABLES = [
        InternalHosts::VARIABLE_JOBS_ENDPOINT,
        InternalHosts::VARIABLE_MIGRATION_HOST,
        InternalHosts::VARIABLE_DOMAIN,
        InternalHosts::VARIABLE_CONSOLE_DOMAIN,
    ];

    /**
     * @param list<string> $expected
     */
    #[DataProvider('configuredValues')]
    public function testConfiguredValueIsReadAsItsHost(string $value, array $expected): void
    {
        foreach ([InternalHosts::VARIABLE_JOBS_ENDPOINT, InternalHosts::VARIABLE_MIGRATION_HOST] as $variable) {
            $this->withEnvironment([$variable => $value], function () use ($variable, $expected): void {
                $this->assertSame($expected, InternalHosts::fromEnvironment()->hosts, $variable);
            });
        }
    }

    /**
     * @return \Iterator<string, array{0: string, 1: list<string>}>
     */
    public static function configuredValues(): \Iterator
    {
        yield 'bare host' => ['appwrite', ['appwrite']];
        yield 'padded host with port' => [' Appwrite:8080 ', ['appwrite']];
        yield 'url with path' => ['https://x/v1', ['x']];
        yield 'bracketed address' => [self::ADDRESS_ENDPOINT, ['[fd00::1]']];
        yield 'unset marker' => ['0', []];
        yield 'unset marker with port' => ['0:80', []];
        yield 'empty' => ['', []];
    }

    #[DataProvider('hostHeaders')]
    public function testOnlyABareAuthorityOfAnInternalHostMatches(string $endpoint, string $host, bool $expected): void
    {
        $this->withEnvironment([InternalHosts::VARIABLE_JOBS_ENDPOINT => $endpoint], function () use ($host, $expected): void {
            $this->assertSame($expected, InternalHosts::fromEnvironment()->matches($host, self::DIRECT));
        });
    }

    /**
     * @return \Iterator<string, array{0: string, 1: string, 2: bool}>
     */
    public static function hostHeaders(): \Iterator
    {
        yield 'host' => [self::JOBS_ENDPOINT, 'appwrite', true];
        yield 'host with port' => [self::JOBS_ENDPOINT, 'appwrite:80', true];
        yield 'upper case host with port' => [self::JOBS_ENDPOINT, 'APPWRITE:80', true];
        yield 'trailing dot' => [self::JOBS_ENDPOINT, 'appwrite.', false];
        yield 'user before another host' => [self::JOBS_ENDPOINT, 'appwrite@evil', false];
        yield 'user before the host' => [self::JOBS_ENDPOINT, 'evil@appwrite', false];
        yield 'empty' => [self::JOBS_ENDPOINT, '', false];
        yield 'public domain' => [self::JOBS_ENDPOINT, self::DOMAIN, false];
        yield 'non-numeric port' => [self::JOBS_ENDPOINT, 'appwrite:abc', false];
        yield 'port out of range' => [self::JOBS_ENDPOINT, 'appwrite:99999', false];
        yield 'port zero' => [self::JOBS_ENDPOINT, 'appwrite:0', false];
        yield 'empty port' => [self::JOBS_ENDPOINT, 'appwrite:', false];
        yield 'signed port' => [self::JOBS_ENDPOINT, 'appwrite:+80', false];
        yield 'path' => [self::JOBS_ENDPOINT, 'appwrite/x', false];
        yield 'query' => [self::JOBS_ENDPOINT, 'appwrite?x', false];
        yield 'fragment' => [self::JOBS_ENDPOINT, 'appwrite#x', false];
        yield 'bracketed address with port' => [self::ADDRESS_ENDPOINT, '[fd00::1]:80', true];
        yield 'upper case bracketed address' => [self::ADDRESS_ENDPOINT, '[FD00::1]', true];
        yield 'unbracketed address' => [self::ADDRESS_ENDPOINT, 'fd00::1', false];
        yield 'unclosed address' => [self::ADDRESS_ENDPOINT, '[fd00::1', false];
        yield 'text after the address' => [self::ADDRESS_ENDPOINT, '[fd00::1]x', false];
    }

    public function testForwardedRequestNeverMatches(): void
    {
        $this->withEnvironment([InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT], function (): void {
            $internalHosts = InternalHosts::fromEnvironment();

            $this->assertFalse($internalHosts->matches('appwrite', self::PROXIED));
            $this->assertFalse($internalHosts->matches('appwrite:80', 'https'));
        });
    }

    public function testPublicDomainIsNeverInternal(): void
    {
        $this->withEnvironment([
            InternalHosts::VARIABLE_JOBS_ENDPOINT => 'https://' . self::DOMAIN,
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
        ], function (): void {
            $internalHosts = InternalHosts::fromEnvironment();

            $this->assertSame([], $internalHosts->hosts);
            $this->assertFalse($internalHosts->matches(self::DOMAIN, self::DIRECT));
        });

        $this->withEnvironment([
            InternalHosts::VARIABLE_MIGRATION_HOST => self::CONSOLE_DOMAIN,
            InternalHosts::VARIABLE_CONSOLE_DOMAIN => self::CONSOLE_DOMAIN,
        ], function (): void {
            $this->assertSame([], InternalHosts::fromEnvironment()->hosts);
        });

        $this->withEnvironment([
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
            InternalHosts::VARIABLE_CONSOLE_DOMAIN => self::CONSOLE_DOMAIN,
        ], function (): void {
            $this->assertSame(['appwrite'], InternalHosts::fromEnvironment()->hosts);
        });
    }

    public function testJobsAndMigrationHostsAreUnique(): void
    {
        $this->withEnvironment([
            InternalHosts::VARIABLE_JOBS_ENDPOINT => self::JOBS_ENDPOINT,
            InternalHosts::VARIABLE_MIGRATION_HOST => 'Appwrite',
        ], function (): void {
            $this->assertSame(['appwrite'], InternalHosts::fromEnvironment()->hosts);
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
