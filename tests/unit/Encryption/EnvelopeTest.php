<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Encryption\Envelope;
use PHPUnit\Framework\TestCase;

final class EnvelopeTest extends TestCase
{
    /** @var array<string, string|false> */
    private array $env = [];

    protected function setUp(): void
    {
        $this->setKey('_APP_OPENSSL_KEY_CURRENT', '1');
        $this->setKey('_APP_OPENSSL_KEY_V1', 'first-key');
    }

    protected function tearDown(): void
    {
        foreach ($this->env as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testAValueOpensWithTheKeyVersionItRecords(): void
    {
        $sealed = Envelope::seal('p/ass"word');
        $this->assertStringNotContainsString('ass', $sealed);

        $this->setKey('_APP_OPENSSL_KEY_V2', 'second-key');
        $this->setKey('_APP_OPENSSL_KEY_CURRENT', '2');
        $this->assertSame('p/ass"word', Envelope::open($sealed));
        $this->assertSame('', Envelope::open(Envelope::seal('')));

        $this->setKey('_APP_OPENSSL_KEY_V1', 'another-key');
        $this->assertNull(Envelope::open($sealed));
    }

    public function testAnythingElseDoesNotOpen(): void
    {
        foreach (['', 'text', '1', '[]', '{}', '{"data":["x"],"method":"aes-128-gcm","iv":"","tag":"","version":"1"}', '{"data":"AA==","method":"aes-128-gcm","iv":"zz","tag":"zz","version":"1"}'] as $value) {
            $this->assertNull(Envelope::open($value), $value);
        }
    }

    public function testNothingIsSealedWithoutAKey(): void
    {
        $this->setKey('_APP_OPENSSL_KEY_V1', '');

        $this->expectException(\RuntimeException::class);
        Envelope::seal('password');
    }

    private function setKey(string $name, string $value): void
    {
        $this->env[$name] ??= \getenv($name);
        \putenv($name . '=' . $value);
    }
}
