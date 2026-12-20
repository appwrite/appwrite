<?php

declare(strict_types=1);

namespace Tests\Unit\Installer;

use Appwrite\Installer\Scheme;
use Appwrite\Network\Https;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class SchemeTest extends TestCase
{
    #[DataProvider('hostnames')]
    public function testDefaultFor(string $hostname, bool $expected): void
    {
        $this->assertSame($expected, Scheme::defaultFor($hostname));
    }

    /**
     * @return \Iterator<string, array{0: string, 1: bool}>
     */
    public static function hostnames(): \Iterator
    {
        yield 'public domain' => ['appwrite.example.com', true];
        yield 'public domain with port' => ['cloud.example.co.uk:8443', true];
        yield 'apex domain' => ['appwrite.io', true];
        yield 'apex domain under a multi-label suffix' => ['example.co.uk', true];
        yield 'mixed case public domain' => ['Appwrite.Example.COM', true];
        yield 'localhost' => ['localhost', false];
        yield 'localhost subdomain' => ['app.localhost', false];
        yield 'test domain' => ['appwrite.test', false];
        yield 'loopback ipv4' => ['127.0.0.1', false];
        yield 'public ipv4' => ['203.0.113.5', false];
        yield 'loopback ipv6' => ['::1', false];
        yield 'bracketed ipv6 with port' => ['[::1]:80', false];
        yield 'single label' => ['appwrite', false];
        yield 'single label that is a tld' => ['dev', false];
        yield 'another single label that is a tld' => ['app', false];
        yield 'bare public suffix' => ['co.uk', false];
        yield 'home network domain' => ['nas.home.arpa', false];
        yield 'onion domain' => ['appwrite.onion', false];
        yield 'lan domain' => ['nas.lan', false];
        yield 'local domain' => ['box.local', false];
        yield 'internal domain' => ['api.internal', false];
        yield 'empty' => ['', false];
    }

    #[DataProvider('existingValues')]
    public function testFromExisting(?string $value, bool $expected): void
    {
        $this->assertSame($expected, Scheme::fromExisting($value));
    }

    /**
     * @return \Iterator<string, array{0: ?string, 1: bool}>
     */
    public static function existingValues(): \Iterator
    {
        yield 'missing' => [null, false];
        yield 'empty' => ['', false];
        yield 'disabled' => [Scheme::DISABLED, false];
        yield 'enabled' => [Scheme::ENABLED, true];
        yield 'legacy true' => ['true', false];
    }

    #[DataProvider('carriedValues')]
    public function testCarried(?string $value, string $expected): void
    {
        $this->assertSame($expected, Scheme::carried($value));
    }

    /**
     * @return \Iterator<string, array{0: ?string, 1: string}>
     */
    public static function carriedValues(): \Iterator
    {
        yield 'missing' => [null, Scheme::DISABLED];
        yield 'empty' => ['', Scheme::DISABLED];
        yield 'disabled' => [Scheme::DISABLED, Scheme::DISABLED];
        yield 'enabled' => [Scheme::ENABLED, Scheme::ENABLED];
        yield 'legacy true' => ['true', 'true'];
    }

    #[DataProvider('nonstandardValues')]
    public function testNonstandard(?string $value, bool $expected): void
    {
        $this->assertSame($expected, Scheme::nonstandard($value));
    }

    /**
     * @return \Iterator<string, array{0: ?string, 1: bool}>
     */
    public static function nonstandardValues(): \Iterator
    {
        yield 'missing' => [null, false];
        yield 'empty' => ['', false];
        yield 'enabled' => [Scheme::ENABLED, false];
        yield 'disabled' => [Scheme::DISABLED, false];
        yield 'legacy true' => ['true', true];
        yield 'legacy false' => ['false', true];
        yield 'upper case enabled' => ['ENABLED', true];
        yield 'padded enabled' => [' enabled', true];
    }

    #[DataProvider('keptValues')]
    public function testKept(bool $upgrade, ?string $value, ?string $expected): void
    {
        $this->assertSame($expected, Scheme::kept($upgrade, $value));
    }

    /**
     * @return \Iterator<string, array{0: bool, 1: ?string, 2: ?string}>
     */
    public static function keptValues(): \Iterator
    {
        yield 'upgrade missing' => [true, null, null];
        yield 'upgrade empty' => [true, '', null];
        yield 'upgrade enabled' => [true, Scheme::ENABLED, null];
        yield 'upgrade disabled' => [true, Scheme::DISABLED, null];
        yield 'upgrade legacy true' => [true, 'true', 'true'];
        yield 'upgrade legacy false' => [true, 'false', 'false'];
        yield 'upgrade upper case enabled' => [true, 'ENABLED', 'ENABLED'];
        yield 'fresh legacy true' => [false, 'true', null];
    }

    #[DataProvider('presets')]
    public function testPreset(bool $upgrade, string $hostname, string $value, bool $expected): void
    {
        $this->assertSame($expected, Scheme::preset($upgrade, $hostname, $value));
    }

    /**
     * @return \Iterator<string, array{0: bool, 1: string, 2: string, 3: bool}>
     */
    public static function presets(): \Iterator
    {
        yield 'upgrade enabled' => [true, 'localhost', Scheme::ENABLED, true];
        yield 'upgrade disabled' => [true, 'appwrite.example.com', Scheme::DISABLED, false];
        yield 'upgrade empty' => [true, 'appwrite.example.com', '', false];
        yield 'upgrade legacy true' => [true, 'appwrite.example.com', 'true', false];
        yield 'fresh public' => [false, 'appwrite.example.com', Scheme::DISABLED, true];
        yield 'fresh localhost' => [false, 'localhost', Scheme::ENABLED, false];
    }

    public function testValue(): void
    {
        $this->assertSame('enabled', Scheme::value(true));
        $this->assertSame('disabled', Scheme::value(false));
    }

    #[DataProvider('redirections')]
    public function testRedirects(bool $enabled, ?bool $previous, bool $previouslyRedirected, bool $explicit, bool $expected): void
    {
        $this->assertSame($expected, Scheme::redirects(
            enabled: $enabled,
            previous: $previous,
            previouslyRedirected: $previouslyRedirected,
            explicit: $explicit,
        ));
    }

    /**
     * @return \Iterator<string, array{0: bool, 1: ?bool, 2: bool, 3: bool, 4: bool}>
     */
    public static function redirections(): \Iterator
    {
        yield 'fresh install enabled' => [true, null, false, false, true];
        yield 'fresh install disabled' => [false, null, false, false, false];
        yield 'fresh install disabled explicitly' => [false, null, false, true, false];
        yield 'upgrade enabled without router stays off' => [true, true, false, false, false];
        yield 'upgrade enabled with router stays on' => [true, true, true, false, true];
        yield 'upgrade turned on' => [true, false, false, false, true];
        yield 'upgrade enabled explicitly' => [true, true, false, true, true];
        yield 'upgrade disabled with router' => [false, true, true, false, false];
        yield 'upgrade disabled explicitly' => [false, true, true, true, false];
        yield 'upgrade stays disabled' => [false, false, false, false, false];
    }

    public function testHeadersWhenEnabled(): void
    {
        $this->assertSame([Https::HEADER_FORWARDED_PROTOCOL => 'https'], Scheme::headers(true));
        $this->assertSame('x-forwarded-proto', \array_key_first(Scheme::headers(true)));
    }

    public function testHeadersWhenDisabled(): void
    {
        $this->assertSame([], Scheme::headers(false));
    }

    #[DataProvider('ports')]
    public function testPort(string $httpsPort, string $expected): void
    {
        $this->assertSame($expected, Scheme::port($httpsPort));
    }

    /**
     * @return \Iterator<string, array{0: string, 1: string}>
     */
    public static function ports(): \Iterator
    {
        yield 'default port' => ['443', ''];
        yield 'default port bound to an interface' => ['127.0.0.1:443', ''];
        yield 'custom port' => ['8443', '8443'];
        yield 'custom port bound to an interface' => ['127.0.0.1:8443', '8443'];
        yield 'empty' => ['', ''];
    }
}
