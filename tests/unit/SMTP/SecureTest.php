<?php

declare(strict_types=1);

namespace Tests\Unit\SMTP;

use Appwrite\SMTP\Secure;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class SecureTest extends TestCase
{
    /**
     * @return \Iterator<string, array{string, Secure, bool}>
     */
    public static function values(): \Iterator
    {
        yield 'starttls' => ['tls', Secure::Tls, false];
        yield 'implicit tls' => ['ssl', Secure::Ssl, false];
        yield 'explicit plaintext' => ['none', Secure::None, true];
        yield 'legacy empty' => ['', Secure::Legacy, true];
    }

    #[DataProvider('values')]
    public function testReadsTheValue(string $value, Secure $expected, bool $plaintext): void
    {
        $secure = Secure::from($value);

        $this->assertSame($expected, $secure);
        $this->assertSame($value, $secure->value, 'the value is the prefix the SMTP adapter takes');
        $this->assertSame($plaintext, $secure->isPlaintext());
        $this->assertSame($plaintext, $secure->warning() !== null, 'only a plaintext server is warned about');
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function unknownValues(): \Iterator
    {
        yield 'spelled out' => ['starttls'];
        yield 'upper case' => ['TLS'];
    }

    #[DataProvider('unknownValues')]
    public function testRejectsAnUnknownValue(string $value): void
    {
        $this->assertNull(Secure::tryFrom($value));
    }

    public function testTheLegacyWarningCallsTheEmptyValueDeprecated(): void
    {
        $warning = Secure::Legacy->warning() ?? '';

        $this->assertStringContainsString('deprecated', $warning);
        $this->assertStringContainsString('tls', $warning);
        $this->assertStringContainsString('ssl', $warning);
        $this->assertStringContainsString('none', $warning);
    }

    public function testTheNoneWarningNamesTheEncryptedValues(): void
    {
        $warning = Secure::None->warning() ?? '';

        $this->assertStringContainsString('plaintext', $warning);
        $this->assertStringContainsString('tls', $warning);
        $this->assertStringContainsString('ssl', $warning);
    }
}
