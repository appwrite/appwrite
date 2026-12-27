<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\TestCase;
use Utopia\Video\DRM;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Key;
use Utopia\Video\Protection;

/**
 * What every DRM provider has to get right.
 *
 * Subclasses build the provider under test; the tests below are the contract
 * an application relies on to treat every provider the same way, which is the
 * whole reason the contract exists.
 *
 * Lives outside both suite directories so PHPUnit never collects it directly.
 */
abstract class Providers extends TestCase
{
    abstract protected function provider(): DRM;

    protected function protection(string $scheme = Protection::CENC, ?Key $key = null): Protection
    {
        return new Protection($scheme, $key ?? Key::random(iv: $scheme === Protection::CBCS));
    }

    /**
     * A FairPlay application certificate, DER: self-signed for these tests,
     * its private key never kept.
     */
    protected static function certificate(): string
    {
        return (string) \file_get_contents(__DIR__.'/resources/fairplay.cer');
    }

    public function testNamesItselfWithALowercaseSlug(): void
    {
        $name = $this->provider()->getName();

        $this->assertNotSame('', $name);
        $this->assertSame(\strtolower($name), $name);
        $this->assertTrue(\ctype_alnum($name), $name.' is not a slug');
    }

    public function testLicensesOnlySystemsProtectionNames(): void
    {
        $systems = $this->provider()->systems();

        $this->assertNotEmpty($systems);

        foreach ($systems as $system) {
            $this->assertArrayHasKey($system, Protection::IDS);
        }
    }

    public function testRefusesASystemItDoesNotServe(): void
    {
        $provider = $this->provider();
        $provider->setTransport(new FakeTransport());
        $others = \array_values(\array_diff(\array_keys(Protection::IDS), $provider->systems()));
        $system = $others[0] ?? 'nothing';

        $this->expectException(Unsupported::class);

        $provider->license($system, 'request', $this->protection());
    }
}
